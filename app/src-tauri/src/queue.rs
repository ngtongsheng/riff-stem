//! The songs, the run that splits them and the saved settings, behind one lock. Commands and the worker change it;
//! every change sends the whole [`AppState`] to the window. Under the lock, writing
//! `app.json` is the slowest step.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sstem_core::CancellationToken;

use crate::app_settings::{self, AppSettings};
use crate::cache_use::InUse;
use crate::export::ExportChoice;
use crate::song_source::Source;
use crate::split_settings::SplitSettings;
use crate::state::{AppState, Song, SongId, SongState};

/// Shortest time between two states that differ only in a song's progress.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// One press of "Split": what holds for all its songs (D8).
#[derive(Debug, Clone)]
pub struct Run {
    pub id: u32,
    pub split: SplitSettings,
    pub save_to: PathBuf,
}

/// A song the worker is on. `cancel` is set when the song is no longer wanted; what the worker reports after that is
/// dropped, because the row is gone or Ready again.
#[derive(Debug, Clone)]
pub struct Job {
    pub song: SongId,
    pub name: String,
    pub source: Source,
    pub cancel: CancellationToken,
    run: u32,
}

#[derive(Clone)]
pub struct Queue(Arc<Shared>);

struct Shared {
    inner: Mutex<Inner>,
    /// Signalled when a run starts, the app closes or the worker stops.
    changed: Condvar,
}

struct Entry {
    song: Song,
    source: Source,
    /// See [`Source::key`].
    key: PathBuf,
    /// The run this song sits out: it was marked Ready again while that run was on, to be split with other settings.
    skips: Option<u32>,
}

struct Inner {
    entries: Vec<Entry>,
    songs_added: SongId,
    run: Option<Run>,
    /// The worker is on a run, which may be cancelled already.
    working: bool,
    /// Held while there is a run or the worker is on one.
    cache_in_use: Option<InUse>,
    runs_started: u32,
    active: Option<Job>,
    settings: AppSettings,
    settings_path: PathBuf,
    default_save_to: PathBuf,
    settings_notice: Option<String>,
    cpu_fallback: Option<String>,
    closing: bool,
    worker_stopped: bool,
    window: Sender<AppState>,
    sent: Instant,
}

impl Queue {
    /// Reads the settings at `settings_path`. `window` gets the state after every change.
    pub fn new(settings_path: PathBuf, default_save_to: PathBuf, window: Sender<AppState>) -> Self {
        let (settings, settings_notice) = app_settings::load(&settings_path);
        Self(Arc::new(Shared {
            inner: Mutex::new(Inner {
                entries: Vec::new(),
                songs_added: 0,
                run: None,
                working: false,
                cache_in_use: None,
                runs_started: 0,
                active: None,
                settings,
                settings_path,
                default_save_to,
                settings_notice,
                cpu_fallback: None,
                closing: false,
                worker_stopped: false,
                window,
                sent: Instant::now(),
            }),
            changed: Condvar::new(),
        }))
    }

    /// Every change leaves the state whole, so a panic elsewhere does not make it unusable.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the window asks for.
impl Queue {
    pub fn state(&self) -> AppState {
        self.lock().state()
    }

    /// The selected model and the run's, each a preset or an id.
    pub fn models_in_use(&self) -> (String, Option<String>) {
        let inner = self.lock();
        let running = inner.run.as_ref().map(|run| run.split.model.clone());
        (inner.settings.split.model.clone(), running)
    }

    /// Appends the songs that are not in the queue yet. During a run they join it.
    pub fn add(&self, sources: Vec<Source>) {
        // Resolving a path reads the disk, so it is done before the lock.
        let keyed: Vec<_> = sources.into_iter().map(|s| (s.key(), s)).collect();
        let mut inner = self.lock();
        for (key, source) in keyed {
            if inner.entries.iter().any(|entry| entry.key == key) {
                continue;
            }
            inner.songs_added += 1;
            let song = Song {
                id: inner.songs_added,
                name: source.name(),
                state: SongState::Ready,
            };
            inner.entries.push(Entry {
                song,
                source,
                key,
                skips: None,
            });
        }
        inner.send();
    }

    /// Stops the song when it is the running one.
    pub fn remove(&self, song: SongId) {
        let mut inner = self.lock();
        if inner.active.as_ref().is_some_and(|job| job.song == song) {
            inner.drop_active();
        }
        inner.entries.retain(|entry| entry.song.id != song);
        inner.send();
    }

    /// Starts a run over every song that is not Done, unless one is on.
    pub fn split(&self, in_use: InUse) {
        let mut inner = self.lock();
        let done = |entry: &Entry| matches!(entry.song.state, SongState::Done(_));
        if inner.closing || inner.run.is_some() || inner.entries.iter().all(done) {
            return;
        }
        for entry in &mut inner.entries {
            if matches!(entry.song.state, SongState::Failed { .. }) {
                entry.song.state = SongState::Ready;
            }
        }
        // Still held when the worker is on a cancelled run.
        inner.cache_in_use.get_or_insert(in_use);
        inner.runs_started += 1;
        inner.run = Some(Run {
            id: inner.runs_started,
            split: inner.settings.split.clone(),
            save_to: inner.save_to(),
        });
        // A run that falls back again says so again.
        inner.cpu_fallback = None;
        inner.change_settings(|settings| settings.last_model = settings.split.model.clone());
        inner.send();
        self.0.changed.notify_all();
    }

    /// Ends the run; its unfinished songs are Ready again.
    pub fn cancel_all(&self) {
        let mut inner = self.lock();
        inner.cancel_run();
        inner.send();
    }

    /// Lets a Done or Failed song be split again, by the next run (D15).
    pub fn mark_ready(&self, song: SongId) {
        let mut inner = self.lock();
        let run = inner.run.as_ref().map(|run| run.id);
        if let Some(entry) = inner.entries.iter_mut().find(|e| e.song.id == song)
            && matches!(
                entry.song.state,
                SongState::Done(_) | SongState::Failed { .. }
            )
        {
            entry.song.state = SongState::Ready;
            entry.skips = run;
            inner.send();
        }
    }

    /// Applies to the next run (D8). Refuses choices the model cannot run with.
    pub fn set_split_settings(&self, mut split: SplitSettings) -> Result<(), String> {
        let model = split.check()?;
        split.unset_defaults(&model);
        let mut inner = self.lock();
        inner.change_settings(|settings| settings.split = split);
        inner.send();
        Ok(())
    }

    /// Applies to the next run (D8). The folder is created when stems are written.
    pub fn set_save_to(&self, folder: PathBuf) -> Result<(), String> {
        if !folder.is_absolute() {
            return Err(format!("{} is not a full folder path", folder.display()));
        }
        let mut inner = self.lock();
        inner.change_settings(|settings| settings.save_to = Some(folder));
        inner.send();
        Ok(())
    }

    /// What `app.json` holds, which can be another folder than the one in use (D3).
    pub fn cache_folder(&self) -> Option<PathBuf> {
        self.lock().settings.cache_folder.clone()
    }

    /// Applies to the next start (D3).
    pub fn set_cache_folder(&self, folder: Option<PathBuf>) {
        let mut inner = self.lock();
        inner.change_settings(|settings| settings.cache_folder = folder);
        inner.send();
    }

    pub fn set_export_choice(&self, export: ExportChoice) {
        let mut inner = self.lock();
        inner.change_settings(|settings| settings.export = export);
        inner.send();
    }

    /// Cancels the run and waits up to `limit` for the worker to stop (D19).
    pub fn close(&self, limit: Duration) {
        let mut inner = self.lock();
        inner.closing = true;
        inner.cancel_run();
        inner.send();
        self.0.changed.notify_all();
        // Stopped or not, the app exits after this.
        drop(
            self.0
                .changed
                .wait_timeout_while(inner, limit, |inner| !inner.worker_stopped),
        );
    }
}

/// What the worker asks for and reports.
impl Queue {
    /// Waits for a run; `None` when the app closes. The worker holds nothing of the run before it any more.
    pub fn next_run(&self) -> Option<Run> {
        let mut inner = self.lock();
        inner.working = false;
        inner.release_cache();
        let mut inner = self
            .0
            .changed
            .wait_while(inner, |inner| !inner.closing && inner.run.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        inner.working = inner.run.is_some();
        inner.run.clone()
    }

    /// The run's next Ready song. `None` when it has no more, which ends it, or when it was cancelled.
    pub fn next_song(&self, run: &Run) -> Option<Job> {
        let mut inner = self.lock();
        if inner.run.as_ref().map(|current| current.id) != Some(run.id) {
            return None;
        }
        let next = inner
            .entries
            .iter_mut()
            .find(|e| e.song.state == SongState::Ready && e.skips != Some(run.id));
        let Some(entry) = next else {
            inner.run = None;
            inner.send();
            return None;
        };
        entry.song.state = match entry.source {
            Source::File(_) => SongState::Splitting { progress: 0.0 },
            Source::Link(_) => SongState::Downloading { progress: None },
        };
        let job = Job {
            song: entry.song.id,
            name: entry.song.name.clone(),
            source: entry.source.clone(),
            cancel: CancellationToken::new(),
            run: run.id,
        };
        inner.active = Some(job.clone());
        inner.send();
        Some(job)
    }

    pub fn rename(&self, job: &Job, name: String) {
        let mut inner = self.lock();
        if let Some(song) = inner.song_of(job) {
            song.name = name;
            inner.send();
        }
    }

    /// Sends a mere rise in progress only when the last state is old enough.
    pub fn update(&self, job: &Job, state: SongState) {
        let mut inner = self.lock();
        let Some(song) = inner.song_of(job) else {
            return;
        };
        let step = std::mem::discriminant(&song.state) == std::mem::discriminant(&state);
        let full = matches!(
            state,
            SongState::Downloading { progress: Some(p) } | SongState::Splitting { progress: p } if p >= 1.0
        );
        song.state = state;
        if !step || full || inner.sent.elapsed() >= PROGRESS_INTERVAL {
            inner.send();
        }
    }

    /// Holds for the whole run, even when the song it showed on is gone.
    pub fn fell_back_to_cpu(&self, job: &Job, reason: String) {
        let mut inner = self.lock();
        if inner.run.as_ref().is_some_and(|run| run.id == job.run) {
            inner.cpu_fallback = Some(reason);
            inner.send();
        }
    }

    pub fn finish(&self, job: &Job, state: SongState) {
        let mut inner = self.lock();
        if let Some(song) = inner.song_of(job) {
            song.state = state;
            inner.active = None;
            inner.send();
        }
    }

    pub fn worker_stopped(&self) {
        self.lock().worker_stopped = true;
        self.0.changed.notify_all();
    }
}

impl Inner {
    fn state(&self) -> AppState {
        AppState {
            songs: self.entries.iter().map(|e| e.song.clone()).collect(),
            running: self.run.is_some(),
            split: self.settings.split.clone(),
            last_model: self.settings.last_model.clone(),
            save_to: self.save_to().display().to_string(),
            export: self.settings.export,
            cpu_fallback: self.cpu_fallback.clone(),
            settings_notice: self.settings_notice.clone(),
        }
    }

    fn send(&mut self) {
        self.sent = Instant::now();
        // Nobody listens any more while the app exits.
        let _ = self.window.send(self.state());
    }

    fn save_to(&self) -> PathBuf {
        let chosen = self.settings.save_to.as_ref();
        chosen.unwrap_or(&self.default_save_to).clone()
    }

    /// The settings hold for this session even when the file cannot be written.
    fn change_settings(&mut self, change: impl FnOnce(&mut AppSettings)) {
        let mut settings = self.settings.clone();
        change(&mut settings);
        if settings != self.settings {
            self.settings_notice = app_settings::save(&self.settings_path, &settings).err();
            self.settings = settings;
        }
    }

    /// The song `job` still stands for.
    fn song_of(&mut self, job: &Job) -> Option<&mut Song> {
        if job.cancel.is_cancelled() {
            return None;
        }
        self.entries
            .iter_mut()
            .map(|entry| &mut entry.song)
            .find(|song| song.id == job.song)
    }

    fn cancel_run(&mut self) {
        self.run = None;
        self.drop_active();
        self.release_cache();
    }

    fn release_cache(&mut self) {
        if self.run.is_none() && !self.working {
            self.cache_in_use = None;
        }
    }

    /// Frees the row at once; the worker stops at its next check (D12).
    fn drop_active(&mut self) {
        if let Some(job) = self.active.take() {
            if let Some(song) = self.song_of(&job) {
                song.state = SongState::Ready;
            }
            job.cancel.cancel();
        }
    }
}
