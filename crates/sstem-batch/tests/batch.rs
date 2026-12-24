//! The per-input API through a fake backend: tiny synthetic WAVs, no ONNX Runtime, no downloads.

use std::cell::{Cell, RefCell};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use sstem_batch::{
    Backend, Batch, ErrorKind, Event, Input, Run, Target, Track, UrlSource, recorded_input,
};
use sstem_core::{
    CancellationToken, ChunkParams, EngineError, Network, Options, RoformerChunk, Separator,
    SpecChunk,
};
use sstem_runtime::{Cache, SourceMeta};
use tempfile::TempDir;

struct Identity;

impl Network for Identity {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        Ok(batch.clone())
    }
}

struct FakeSource;

impl UrlSource for FakeSource {
    fn open(
        &self,
        url: &str,
        _events: &mut dyn FnMut(sstem_runtime::Event),
    ) -> sstem_runtime::Result<(SourceMeta, Box<dyn Read>)> {
        Ok((meta(url), Box::new(Cursor::new(wav_bytes()))))
    }
}

fn meta(url: &str) -> SourceMeta {
    SourceMeta {
        url: url.to_owned(),
        title: "A title".to_owned(),
        duration: Some(1.5),
    }
}

#[derive(Default)]
struct Fake<'a> {
    loads: Option<&'a Cell<usize>>,
    /// The cache the URL source was asked for.
    url_cache: Option<&'a RefCell<Option<PathBuf>>>,
}

impl Backend for Fake<'_> {
    fn load(
        &self,
        options: &Options,
        _events: &mut dyn FnMut(sstem_runtime::Event),
    ) -> sstem_core::Result<Separator> {
        if let Some(loads) = self.loads {
            loads.set(loads.get() + 1);
        }
        let chunk = ChunkParams::Roformer(RoformerChunk {
            n_fft: 32,
            hop: 8,
            dim_t: 17,
            num_overlap: 4,
        });
        let stems = ["vocals".to_owned(), "instrumental".to_owned()];
        Separator::with_network(Box::new(Identity), &chunk, &stems, 1, options)
    }

    fn url_source(
        &self,
        _yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        _events: &mut dyn FnMut(sstem_runtime::Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        if let Some(asked) = self.url_cache {
            asked.replace(cache.map(|cache| cache.root().to_owned()));
        }
        Ok(Box::new(FakeSource))
    }
}

fn wav_bytes() -> Vec<u8> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for i in 0..1_400 {
        writer
            .write_sample(((i as f32 * 0.07).sin() * 8_000.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

fn song(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, wav_bytes()).unwrap();
    path
}

fn target(dir: &Path, base: &str) -> Target {
    Target {
        dir: dir.join(base),
        base: base.to_owned(),
    }
}

#[test]
fn the_model_is_reused_until_it_is_unloaded() {
    let dir = TempDir::new().unwrap();
    let file = song(dir.path(), "song.wav");
    let loads = Cell::new(0);
    let mut batch = Batch::new(
        Fake {
            loads: Some(&loads),
            ..Fake::default()
        },
        Run::default(),
    );
    let separate = |batch: &mut Batch<Fake<'_>>, base: &str| {
        let place = |_: &Track<'_>| target(dir.path(), base);
        let cancel = CancellationToken::new();
        let done = batch
            .separate(Input::File(&file), place, &cancel, &mut |_| {})
            .unwrap();
        assert!(!done.cached);
        assert!(done.stems.iter().all(|stem| stem.path.is_file()));
    };
    separate(&mut batch, "one");
    separate(&mut batch, "two");
    assert_eq!(loads.get(), 1);
    batch.unload();
    separate(&mut batch, "three");
    assert_eq!(loads.get(), 2);
}

#[test]
fn a_cancelled_input_leaves_no_files_and_the_next_one_runs() {
    let dir = TempDir::new().unwrap();
    let file = song(dir.path(), "song.wav");
    let out = dir.path().join("out");
    let loads = Cell::new(0);
    let mut batch = Batch::new(
        Fake {
            loads: Some(&loads),
            ..Fake::default()
        },
        Run::default(),
    );

    let cancel = CancellationToken::new();
    let error = batch
        .separate(
            Input::File(&file),
            |_| target(&out, "first"),
            &cancel,
            &mut |event| {
                if matches!(event, Event::Progress { .. }) {
                    cancel.cancel();
                }
            },
        )
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
    assert!(!out.exists());

    let done = batch
        .separate(
            Input::File(&file),
            |_| target(&out, "second"),
            &CancellationToken::new(),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(done.stems.len(), 2);
    assert_eq!(loads.get(), 1);
}

#[test]
fn a_url_is_placed_by_its_title_and_the_sidecar_names_its_input() {
    const URL: &str = "https://fake.test/song";
    let dir = TempDir::new().unwrap();
    let mut batch = Batch::new(Fake::default(), Run::default());
    let mut events = Vec::new();
    let mut sha256 = String::new();
    let done = batch
        .separate(
            Input::Url(URL),
            |track| {
                sha256 = track.sha256.to_owned();
                target(dir.path(), &track.source.unwrap().title)
            },
            &CancellationToken::new(),
            &mut |event| events.push(event),
        )
        .unwrap();
    assert_eq!(done.source, Some(meta(URL)));
    let folder = dir.path().join("A title");
    assert_eq!(done.stems[0].path, folder.join("A title.vocals.wav"));
    assert_eq!(done.sidecar, folder.join("A title.sstem.json"));
    assert_eq!(events[0], Event::Source(meta(URL)));
    assert!(matches!(
        events.last(),
        Some(Event::Progress { fraction: 1.0, .. })
    ));
    assert_eq!(recorded_input(&folder, "A title"), Some(sha256));
    assert_eq!(recorded_input(&folder, "Another"), None);
}

// The platforms where a missing ffmpeg is fetched into the cache.
#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
#[test]
fn the_cache_of_the_run_is_used_instead_of_the_environment_s() {
    const NAME: &str = "the_cache_of_the_run_is_used_instead_of_the_environment_s";
    const CHILD: &str = "SSTEM_BATCH_CACHE_TEST";
    if let Some(dir) = std::env::var_os(CHILD) {
        return use_the_cache_of_the_run(Path::new(&dir));
    }
    let dir = TempDir::new().unwrap();
    // Files, not folders: nothing can be installed into them, so nothing is downloaded and the error names the one used.
    std::fs::write(dir.path().join("chosen"), "").unwrap();
    std::fs::write(dir.path().join("environment"), "").unwrap();
    // A child process: its environment can differ, and an ffmpeg on PATH would hide the cache.
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([NAME, "--exact"])
        .env(CHILD, dir.path())
        .env("SSTEM_CACHE", dir.path().join("environment"))
        .env("PATH", dir.path())
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success() && out.contains("1 passed"), "{out}");
}

#[cfg(any(windows, all(target_os = "linux", target_arch = "x86_64")))]
fn use_the_cache_of_the_run(dir: &Path) {
    use sstem_core::audio::Format;

    let chosen = dir.join("chosen");
    let url_cache = RefCell::new(None);
    let failure = |input: Input<'_>, format| {
        let options = Options {
            format,
            cache: Some(Cache::new(&chosen)),
            ..Options::default()
        };
        let backend = Fake {
            url_cache: Some(&url_cache),
            ..Fake::default()
        };
        let run = Run {
            options,
            ..Run::default()
        };
        Batch::new(backend, run)
            .separate(
                input,
                |_| target(dir, "out"),
                &CancellationToken::new(),
                &mut |_| {},
            )
            .unwrap_err()
            .to_string()
    };
    let used = chosen.join("tools").display().to_string();

    // Only ffmpeg could read this, for the decode.
    let decode = failure(Input::Bytes(b"not audio".to_vec()), Format::Wav);
    assert!(decode.contains(&used), "{decode}");
    // M4A needs ffmpeg before the separation; the URL source comes first.
    let write = failure(Input::Url("https://fake.test/song"), Format::M4a);
    assert!(write.contains(&used), "{write}");
    assert_eq!(url_cache.borrow().as_deref(), Some(chosen.as_path()));
}
