//! The queue and its worker on a fake backend: tiny synthetic songs in a temp folder, no ONNX Runtime, no downloads.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use sstem_batch::{Backend, UrlSource};
use sstem_core::audio::{self, Format, Pcm};
use sstem_core::{ChunkParams, EngineError, Network, Options, RoformerChunk, Separator, SpecChunk};
use sstem_runtime::{Cache, Event, SourceMeta};
use tempfile::TempDir;

use crate::app_settings;
use crate::cache_use::{CacheGate, CacheUse};
use crate::queue::Queue;
use crate::song_source::Source;
use crate::split_settings::SplitSettings;
use crate::state::{AppState, SongState, Stems};
use crate::worker;

const PATIENCE: Duration = Duration::from_secs(20);
const LINK: &str = "https://fake.test/song";

/// While closed, the model stands still in the middle of a song.
#[derive(Default)]
struct Gate {
    state: Mutex<GateState>,
    changed: Condvar,
}

#[derive(Default)]
struct GateState {
    closed: bool,
    /// The model stands at the closed gate.
    reached: bool,
}

impl Gate {
    fn set_closed(&self, closed: bool) {
        *self.state.lock().unwrap() = GateState {
            closed,
            reached: false,
        };
        self.changed.notify_all();
    }

    fn pass(&self) {
        let mut state = self.state.lock().unwrap();
        state.reached = state.closed;
        self.changed.notify_all();
        drop(self.changed.wait_while(state, |s| s.closed).unwrap());
    }

    fn wait_until_reached(&self) {
        let state = self.state.lock().unwrap();
        let (state, wait) = self
            .changed
            .wait_timeout_while(state, PATIENCE, |s| !s.reached)
            .unwrap();
        drop(state);
        assert!(!wait.timed_out());
    }
}

struct Identity(Fake);

impl Network for Identity {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        self.0.gate.pass();
        assert!(!self.0.breaks.swap(false, Ordering::SeqCst), "broken model");
        Ok(batch.clone())
    }
}

struct FakeSource;

impl UrlSource for FakeSource {
    fn open(
        &self,
        url: &str,
        _events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<(SourceMeta, Box<dyn Read>)> {
        let dir = tempfile::tempdir().unwrap();
        let bytes = fs::read(song(dir.path(), "link.wav", 0.3)).unwrap();
        let meta = SourceMeta {
            url: url.to_owned(),
            title: "A: title".to_owned(),
            duration: None,
        };
        Ok((meta, Box::new(Cursor::new(bytes))))
    }
}

#[derive(Clone, Default)]
struct Fake {
    gate: Arc<Gate>,
    loads: Arc<AtomicUsize>,
    /// The next chunk the model runs panics.
    breaks: Arc<AtomicBool>,
    /// What every model load reports.
    events: Vec<Event>,
}

impl Backend for Fake {
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        assert!(options.cache.is_some(), "a run uses the app's cache");
        self.loads.fetch_add(1, Ordering::SeqCst);
        self.events.iter().cloned().for_each(events);
        let chunk = ChunkParams::Roformer(RoformerChunk {
            n_fft: 32,
            hop: 8,
            dim_t: 17,
            num_overlap: 4,
        });
        let stems = ["vocals".to_owned(), "instrumental".to_owned()];
        let network = Box::new(Identity(self.clone()));
        Separator::with_network(network, &chunk, &stems, 1, options)
    }

    fn url_source(
        &self,
        _yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        _events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        assert!(cache.is_some(), "a link uses the app's cache");
        Ok(Box::new(FakeSource))
    }
}

/// A short tone; another `pitch` is another input.
fn song(dir: &Path, name: &str, pitch: f32) -> PathBuf {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let tone: Vec<f32> = (0..1_400).map(|i| (i as f32 * pitch).sin() * 0.3).collect();
    let pcm = Pcm {
        channels: [tone.clone(), tone],
    };
    audio::write(&path, &pcm, Format::Wav).unwrap();
    path
}

struct App {
    dir: TempDir,
    fake: Fake,
    queue: Queue,
    gate: CacheGate,
    states: Receiver<AppState>,
}

impl App {
    fn new(events: Vec<Event>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake {
            events,
            ..Fake::default()
        };
        let (window, states) = mpsc::channel();
        let settings = dir.path().join(app_settings::FILE);
        let queue = Queue::new(settings, dir.path().join("Stems"), window);
        let backend = fake.clone();
        let cache = Cache::new(dir.path().join("cache"));
        worker::start(queue.clone(), cache, move || backend.clone()).unwrap();
        Self {
            dir,
            fake,
            queue,
            gate: CacheGate::default(),
            states,
        }
    }

    fn add(&self, name: &str, pitch: f32) -> PathBuf {
        let path = song(self.dir.path(), name, pitch);
        self.queue.add(vec![Source::File(path.clone())]);
        path
    }

    /// Every state up to the first that `wanted` accepts.
    fn states_until(&self, wanted: impl Fn(&AppState) -> bool) -> Vec<AppState> {
        let mut seen = Vec::new();
        loop {
            let state = self.states.recv_timeout(PATIENCE).unwrap();
            let found = wanted(&state);
            seen.push(state);
            if found {
                return seen;
            }
        }
    }

    fn wait(&self, wanted: impl Fn(&AppState) -> bool) -> AppState {
        self.states_until(wanted).pop().unwrap()
    }

    fn split(&self) {
        self.queue.split(self.gate.enter(CacheUse::Split).unwrap());
    }

    /// Starts a run whose first song stops inside the model.
    fn split_and_hold(&self) {
        self.fake.gate.set_closed(true);
        self.split();
        self.fake.gate.wait_until_reached();
        // Only what happens from here on is of interest.
        while self.states.try_recv().is_ok() {}
    }

    fn split_to_the_end(&self) -> AppState {
        self.split();
        self.wait(|state| state.running);
        self.wait(|state| !state.running)
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.fake.gate.set_closed(false);
        self.queue.close(PATIENCE);
    }
}

fn kind(state: &SongState) -> &'static str {
    match state {
        SongState::Ready => "ready",
        SongState::Downloading { .. } => "downloading",
        SongState::Splitting { .. } => "splitting",
        SongState::Done(_) => "done",
        SongState::Failed { .. } => "failed",
    }
}

fn kinds(state: &AppState) -> Vec<&'static str> {
    state.songs.iter().map(|song| kind(&song.state)).collect()
}

fn done(state: &AppState, index: usize) -> &Stems {
    match &state.songs[index].state {
        SongState::Done(stems) => stems,
        other => panic!("song {index} is {other:?}"),
    }
}

#[test]
fn songs_are_split_in_order_through_one_model() {
    let app = App::new(Vec::new());
    for (name, pitch) in [("one.wav", 0.05), ("two.wav", 0.06), ("three.wav", 0.07)] {
        app.add(name, pitch);
    }
    app.split();
    app.wait(|state| state.running);
    let mut steps: Vec<Vec<&str>> = Vec::new();
    for state in app.states_until(|state| !state.running) {
        let step = kinds(&state);
        if steps.last() != Some(&step) {
            steps.push(step);
        }
    }
    assert_eq!(
        steps,
        [
            ["splitting", "ready", "ready"],
            ["done", "ready", "ready"],
            ["done", "splitting", "ready"],
            ["done", "done", "ready"],
            ["done", "done", "splitting"],
            ["done", "done", "done"],
        ]
    );
    assert_eq!(app.fake.loads.load(Ordering::SeqCst), 1);
}

#[test]
fn removing_the_running_song_lets_the_next_one_start() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    app.add("two.wav", 0.06);
    app.split_and_hold();
    app.queue.remove(1);
    let state = app.queue.state();
    assert_eq!((kinds(&state), state.running), (vec!["ready"], true));
    app.fake.gate.set_closed(false);
    let end = app.wait(|state| !state.running);
    assert_eq!(end.songs[0].name, "two");
    assert_eq!(kinds(&end), ["done"]);
    assert!(!app.dir.path().join("Stems/one").exists());
}

#[test]
fn cancel_all_frees_the_rows_at_once_and_the_next_run_works() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    app.add("two.wav", 0.06);
    app.split_and_hold();
    app.queue.cancel_all();
    let state = app.queue.state();
    assert_eq!(
        (kinds(&state), state.running),
        (vec!["ready", "ready"], false)
    );
    // The model still stands in the cancelled song when the next run is asked for.
    app.split();
    app.fake.gate.set_closed(false);
    let end = app.wait(|state| kinds(state) == ["done", "done"] && !state.running);
    assert_eq!(done(&end, 0).stems, ["vocals", "instrumental"]);
}

#[test]
fn a_failed_song_does_not_stop_the_run_and_is_tried_again_by_the_next() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    let two = app.add("two.wav", 0.06);
    app.add("three.wav", 0.07);
    fs::remove_file(&two).unwrap();
    let end = app.split_to_the_end();
    assert_eq!(kinds(&end), ["done", "failed", "done"]);
    let SongState::Failed { reason } = &end.songs[1].state else {
        unreachable!();
    };
    assert!(reason.contains("two.wav"), "{reason}");
    song(app.dir.path(), "two.wav", 0.06);
    assert_eq!(kinds(&app.split_to_the_end()), ["done", "done", "done"]);
}

#[test]
fn a_panic_fails_only_its_song_and_the_model_is_loaded_again() {
    let app = App::new(Vec::new());
    for (name, pitch) in [("one.wav", 0.05), ("two.wav", 0.06), ("three.wav", 0.07)] {
        app.add(name, pitch);
    }
    app.fake.breaks.store(true, Ordering::SeqCst);
    let end = app.split_to_the_end();
    assert_eq!(kinds(&end), ["failed", "done", "done"]);
    let SongState::Failed { reason } = &end.songs[0].state else {
        unreachable!();
    };
    assert!(reason.contains("broken model"), "{reason}");
    assert_eq!(app.fake.loads.load(Ordering::SeqCst), 2);
    assert_eq!(kinds(&app.split_to_the_end()), ["done", "done", "done"]);
}

#[test]
fn a_run_takes_added_songs_and_keeps_the_settings_it_started_with() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    app.split_and_hold();
    app.add("two.wav", 0.06);
    let fast = SplitSettings {
        model: "fast".to_owned(),
        ..SplitSettings::default()
    };
    app.queue.set_split_settings(fast).unwrap();
    let elsewhere = app.dir.path().join("Elsewhere");
    app.queue.set_save_to(elsewhere.clone()).unwrap();
    app.fake.gate.set_closed(false);
    let end = app.wait(|state| !state.running);
    assert_eq!(kinds(&end), ["done", "done"]);
    assert_eq!(done(&end, 0).model, done(&end, 1).model);
    let folder = app.dir.path().join("Stems").join("two");
    assert_eq!(Path::new(&done(&end, 1).folder), folder);
    assert_eq!(end.last_model, "best");

    let best = done(&end, 1).model.clone();
    app.queue.mark_ready(2);
    let end = app.split_to_the_end();
    assert_ne!(done(&end, 1).model, best);
    assert_eq!(Path::new(&done(&end, 1).folder), elsewhere.join("two"));
    assert_eq!(end.last_model, "fast");
    let (saved, _) = app_settings::load(&app.dir.path().join(app_settings::FILE));
    assert_eq!(saved.last_model, "fast");
    assert_eq!(saved.save_to, Some(elsewhere));
}

#[test]
fn a_song_marked_ready_during_a_run_waits_for_the_next() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    app.split_to_the_end();
    app.add("two.wav", 0.06);
    app.split_and_hold();
    app.queue.mark_ready(1);
    app.fake.gate.set_closed(false);
    let end = app.wait(|state| !state.running);
    assert_eq!(kinds(&end), ["ready", "done"]);
    assert_eq!(kinds(&app.split_to_the_end()), ["done", "done"]);
}

#[test]
fn a_song_keeps_its_folder_and_never_takes_that_of_another() {
    let app = App::new(Vec::new());
    let folder = |state: &AppState, index: usize| {
        let folder = Path::new(&done(state, index).folder);
        let stem = format!(
            "{}.vocals.flac",
            folder.file_name().unwrap().to_str().unwrap()
        );
        assert!(folder.join(stem).is_file());
        folder.strip_prefix(app.dir.path()).unwrap().to_owned()
    };
    app.add("a/Song.wav", 0.05);
    assert_eq!(folder(&app.split_to_the_end(), 0), Path::new("Stems/Song"));

    // The same song and settings: found, not split.
    app.queue.mark_ready(1);
    assert_eq!(folder(&app.split_to_the_end(), 0), Path::new("Stems/Song"));
    assert_eq!(app.fake.loads.load(Ordering::SeqCst), 1);

    // The same song, split another way.
    let vocals = SplitSettings {
        stems: Some(vec!["vocals".to_owned()]),
        ..SplitSettings::default()
    };
    app.queue.set_split_settings(vocals.clone()).unwrap();
    app.queue.mark_ready(1);
    let end = app.split_to_the_end();
    assert_eq!(folder(&end, 0), Path::new("Stems/Song"));
    assert_eq!(done(&end, 0).stems, ["vocals"]);
    assert_eq!(app.fake.loads.load(Ordering::SeqCst), 2);

    app.add("b/Song.wav", 0.06);
    let end = app.split_to_the_end();
    assert_eq!(folder(&end, 1), Path::new("Stems/Song (2)"));

    let sample = SplitSettings {
        sample: true,
        ..vocals
    };
    app.queue.set_split_settings(sample).unwrap();
    app.queue.mark_ready(1);
    let end = app.split_to_the_end();
    assert_eq!(folder(&end, 0), Path::new("Stems/Song.sample"));
    assert!(app.dir.path().join("Stems/Song/Song.vocals.flac").is_file());
}

#[test]
fn a_link_shows_its_title_once_known_and_is_added_once() {
    let app = App::new(Vec::new());
    let link = Source::Link(LINK.to_owned());
    app.queue.add(vec![link.clone(), link.clone()]);
    app.queue.add(vec![link]);
    assert_eq!(app.queue.state().songs.len(), 1);
    app.split();
    let states = app.states_until(|state| state.running && kinds(state) == ["done"]);
    let fetching = SongState::Downloading { progress: None };
    let names: Vec<_> = states
        .iter()
        .filter(|state| state.songs.iter().any(|song| song.state == fetching))
        .map(|state| state.songs[0].name.as_str())
        .collect();
    assert_eq!(names, [LINK, "A: title"]);
    let folder = app.dir.path().join("Stems").join("A_ title");
    assert_eq!(Path::new(&done(states.last().unwrap(), 0).folder), folder);
}

#[test]
fn loading_shows_downloads_and_leaves_a_waiting_song_ready() {
    let download = |done, total| Event::Download {
        what: "model".to_owned(),
        done,
        total,
    };
    let app = App::new(vec![
        download(4, 4),
        Event::Queued { position: 1 },
        download(1, 0),
    ]);
    app.add("one.wav", 0.05);
    app.split();
    let mut steps = Vec::new();
    for state in app.states_until(|state| kinds(state) == ["done"]) {
        let step = state.songs[0].state.clone();
        if !matches!(step, SongState::Splitting { .. }) && steps.last() != Some(&step) {
            steps.push(step);
        }
    }
    steps.pop();
    assert_eq!(
        steps,
        [
            SongState::Ready,
            SongState::Downloading {
                progress: Some(1.0)
            },
            SongState::Ready,
            SongState::Downloading { progress: None },
        ]
    );
}

#[test]
fn a_fallback_to_the_cpu_is_noted_until_the_next_run() {
    let app = App::new(vec![Event::Fallback {
        from: "CUDA".to_owned(),
        to: "CPU".to_owned(),
        reason: "no driver".to_owned(),
    }]);
    app.add("one.wav", 0.05);
    let end = app.split_to_the_end();
    assert_eq!(end.cpu_fallback.as_deref(), Some("no driver"));
    // Found on disk, so nothing runs on the CPU.
    app.queue.mark_ready(1);
    assert_eq!(app.split_to_the_end().cpu_fallback, None);
}

#[test]
fn settings_a_model_cannot_run_with_are_refused() {
    let app = App::new(Vec::new());
    let before = app.queue.state();
    let wrong = SplitSettings {
        window: Some(512),
        ..SplitSettings::default()
    };
    assert!(app.queue.set_split_settings(wrong).is_err());
    assert!(app.queue.set_save_to(PathBuf::from("Stems")).is_err());
    assert_eq!(app.queue.state(), before);
}

#[test]
fn closing_cancels_the_run_and_waits_for_the_worker_up_to_the_limit() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    app.split_and_hold();
    let started = Instant::now();
    app.queue.close(Duration::from_millis(50));
    assert!(started.elapsed() >= Duration::from_millis(50));
    let state = app.queue.state();
    assert_eq!((kinds(&state), state.running), (vec!["ready"], false));

    app.fake.gate.set_closed(false);
    let started = Instant::now();
    app.queue.close(PATIENCE);
    assert!(started.elapsed() < PATIENCE);
}

#[test]
fn the_cache_is_in_use_until_the_worker_lets_go_of_the_model() {
    let app = App::new(Vec::new());
    app.add("one.wav", 0.05);
    app.split_and_hold();
    assert!(app.gate.clear(|| ()).is_err());

    // The row is free at once, but the model still stands in the cancelled song.
    app.queue.cancel_all();
    assert!(!app.queue.state().running);
    assert!(app.gate.clear(|| ()).is_err());

    app.fake.gate.set_closed(false);
    let started = Instant::now();
    while app.gate.clear(|| ()).is_err() {
        assert!(started.elapsed() < PATIENCE);
        std::thread::yield_now();
    }
    assert_eq!(kinds(&app.split_to_the_end()), ["done"]);
}
