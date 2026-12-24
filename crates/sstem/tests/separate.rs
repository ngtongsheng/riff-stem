//! `separate` in process through the backend seam (D1): a fake network, tiny synthetic WAVs, no ORT or downloads.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde_json::Value;
use sstem::{Backend, Io, run};
use sstem_batch::UrlSource;
use sstem_core::{
    CancellationToken, ChunkParams, EngineError, Error, Network, Options, RoformerChunk, Separator,
    SpecChunk, VrBand, VrChunk, VrLayout,
};
use sstem_runtime::{Cache, Event, Registry, SourceMeta};
use tempfile::TempDir;

struct Identity;

impl Network for Identity {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        Ok(batch.clone())
    }
}

/// Ctrl+C arriving while a batch runs.
struct Interrupted(CancellationToken);

impl Network for Interrupted {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        self.0.cancel();
        Ok(batch.clone())
    }
}

/// A VR mask of ones: the input without the 128 frames of context on each side of a window.
struct VrIdentity;

impl Network for VrIdentity {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        const DROPPED: usize = 128;
        let [items, channels, rows, window] = batch.shape();
        let roi = window - 2 * DROPPED;
        let mask = vec![1.0; items * channels * rows * roi];
        Ok(SpecChunk::from_vec([items, channels, rows, roi], mask).unwrap())
    }
}

/// One band over a tiny spectrum, so the VR maths stays cheap.
fn tiny_vr() -> ChunkParams {
    ChunkParams::Vr(VrChunk {
        layout: VrLayout {
            name: "test".to_owned(),
            bins: 32,
            sr: 44_100,
            pre_filter_start: 31,
            pre_filter_stop: 32,
            mid_side: false,
            mid_side_b2: false,
            bands: vec![VrBand {
                sr: 44_100,
                hl: 16,
                n_fft: 64,
                crop_start: 0,
                crop_stop: 32,
                hpf_start: None,
                hpf_stop: None,
                lpf_start: None,
                lpf_stop: None,
                convert_channels: None,
            }],
        },
        arch_size: 123_821,
        nout: None,
        nout_lstm: None,
        v5_1: false,
    })
}

#[derive(Default)]
struct Fake {
    loads: Cell<usize>,
    resolves: Cell<usize>,
    out_of_memory: bool,
    interrupt: bool,
    cancel: RefCell<CancellationToken>,
}

/// Serves the tiny WAV under a title that needs sanitising; a URL containing `broken` fails.
struct FakeSource;

impl UrlSource for FakeSource {
    fn open(
        &self,
        url: &str,
        _events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<(SourceMeta, Box<dyn Read>)> {
        if url.contains("broken") {
            return Err(sstem_runtime::Error::Source {
                reason: "ERROR: video unavailable".to_owned(),
            });
        }
        let meta = SourceMeta {
            url: url.to_owned(),
            title: "a/b: c?".to_owned(),
            duration: Some(1.5),
        };
        Ok((meta, Box::new(Cursor::new(wav_bytes()))))
    }
}

impl Backend for Fake {
    fn watch_interrupt(&self, cancel: &CancellationToken) {
        self.cancel.replace(cancel.clone());
    }

    fn load(
        &self,
        options: &Options,
        _events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        self.loads.set(self.loads.get() + 1);
        if self.out_of_memory {
            return Err(Error::OutOfMemory("fake".to_owned()));
        }
        let stems = ["vocals".to_owned(), "instrumental".to_owned()];
        let registry = Registry::embedded().expect("the embedded registry parses");
        let vr = registry
            .find(&options.model)
            .is_ok_and(|model| matches!(model.chunk, ChunkParams::Vr(_)));
        if vr {
            return Separator::with_network(Box::new(VrIdentity), &tiny_vr(), &stems, 1, options);
        }
        let chunk = ChunkParams::Roformer(RoformerChunk {
            n_fft: 32,
            hop: 8,
            dim_t: 17,
            num_overlap: 4,
        });
        let network: Box<dyn Network> = if self.interrupt {
            Box::new(Interrupted(self.cancel.borrow().clone()))
        } else {
            Box::new(Identity)
        };
        Separator::with_network(network, &chunk, &stems, 1, options)
    }

    fn url_source(
        &self,
        _yt_dlp: Option<&Path>,
        _cache: Option<&Cache>,
        _events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        self.resolves.set(self.resolves.get() + 1);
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
    for i in 0..700 {
        let sample = ((i as f32 * 0.13).sin() * 8_000.0) as i16;
        writer.write_sample(sample).unwrap();
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

fn song(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, wav_bytes()).unwrap();
    path
}

struct Ran {
    code: u8,
    report: Value,
    events: Vec<Value>,
}

/// Runs `separate --out <dir>/out <args>` with JSON output.
fn separate(backend: &Fake, dir: &Path, stdin: &[u8], args: &[&str]) -> Ran {
    let out = dir.join("out");
    let mut argv: Vec<OsString> = ["sstem", "separate", "--out"].map(Into::into).into();
    argv.push(out.into());
    argv.extend(args.iter().map(Into::into));
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let io = Io {
        stdin: &mut Cursor::new(stdin),
        stdin_tty: false,
        stdout: &mut stdout,
        stdout_tty: false,
        stderr: &mut stderr,
        stderr_tty: false,
    };
    let code = run(argv, io, backend);
    Ran {
        code,
        report: serde_json::from_slice(&stdout).expect("stdout is one JSON object"),
        events: String::from_utf8(stderr)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).expect("stderr is NDJSON"))
            .collect(),
    }
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn stem_paths(result: &Value) -> Vec<PathBuf> {
    let stems = result["stems"].as_array().unwrap();
    stems
        .iter()
        .map(|s| PathBuf::from(s["path"].as_str().unwrap()))
        .collect()
}

#[test]
fn two_files_share_one_load_and_write_their_stems() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (song(dir.path(), "a.wav"), song(dir.path(), "b.wav"));
    let backend = Fake::default();
    let ran = separate(&backend, dir.path(), &[], &[text(&a), text(&b)]);
    assert_eq!(ran.code, 0);
    assert_eq!(ran.report["status"], "ok");
    let results = ran.report["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    for result in results {
        assert_eq!(result["status"], "ok");
        let paths = stem_paths(result);
        assert_eq!(paths.len(), 2);
        assert!(paths.iter().all(|p| p.is_file()));
    }
    assert_eq!(backend.loads.get(), 1);
}

#[test]
fn a_missing_file_and_a_good_one_is_partial() {
    let dir = TempDir::new().unwrap();
    let good = song(dir.path(), "good.wav");
    let missing = dir.path().join("missing.wav");
    let ran = separate(
        &Fake::default(),
        dir.path(),
        &[],
        &[text(&missing), text(&good)],
    );
    assert_eq!(ran.code, 7);
    assert_eq!(ran.report["status"], "partial");
    assert_eq!(ran.report["results"][0]["error"]["kind"], "input");
    assert_eq!(ran.report["results"][1]["status"], "ok");
}

#[test]
fn mdx_flags_on_another_model_are_an_input_error() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    for flags in [&["--denoise"][..], &["--overlap", "0.5"]] {
        let args = [flags, &[text(&a)]].concat();
        let ran = separate(&Fake::default(), dir.path(), &[], &args);
        assert_eq!(ran.code, 2, "{flags:?}");
        assert_eq!(ran.report["results"][0]["error"]["kind"], "input");
    }
}

#[test]
fn vr_flags_on_another_model_are_an_input_error() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    for flags in [
        &["--window", "512"][..],
        &["--aggression", "-5"],
        &["--tta"],
        &["--post-process"],
    ] {
        let args = [flags, &[text(&a)]].concat();
        let ran = separate(&Fake::default(), dir.path(), &[], &args);
        assert_eq!(ran.code, 2, "{flags:?}");
        let error = &ran.report["results"][0]["error"];
        assert_eq!(error["kind"], "input");
        assert!(error["message"].as_str().unwrap().contains("VR"));
    }
}

#[test]
fn stdin_is_named_stdin() {
    let dir = TempDir::new().unwrap();
    let ran = separate(&Fake::default(), dir.path(), &wav_bytes(), &["-"]);
    assert_eq!(ran.code, 0);
    assert_eq!(ran.report["results"][0]["input"], "-");
    assert!(dir.path().join("out/stdin.vocals.wav").is_file());
}

#[test]
fn a_load_failure_fails_every_input_without_reloading() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (song(dir.path(), "a.wav"), song(dir.path(), "b.wav"));
    let backend = Fake {
        out_of_memory: true,
        ..Fake::default()
    };
    let ran = separate(&backend, dir.path(), &[], &[text(&a), text(&b)]);
    assert_eq!(ran.code, 5);
    assert_eq!(ran.report["status"], "failed");
    for result in ran.report["results"].as_array().unwrap() {
        assert_eq!(result["status"], "failed");
        assert_eq!(result["error"]["code"], 5);
        assert_eq!(result["error"]["kind"], "out_of_memory");
    }
    assert_eq!(backend.loads.get(), 1);
}

#[test]
fn a_cancel_mid_run_writes_nothing_and_stops_the_batch() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (song(dir.path(), "a.wav"), song(dir.path(), "b.wav"));
    let backend = Fake {
        interrupt: true,
        ..Fake::default()
    };
    let ran = separate(&backend, dir.path(), &[], &[text(&a), text(&b)]);
    assert_eq!(ran.code, 130);
    for result in ran.report["results"].as_array().unwrap() {
        assert_eq!(result["error"]["kind"], "cancelled");
    }
    // Neither stems, sidecars nor `.part` files.
    let left = std::fs::read_dir(dir.path().join("out")).map_or(0, Iterator::count);
    assert_eq!(left, 0);
}

#[test]
fn an_unreadable_input_never_loads_the_model() {
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("missing.wav");
    let backend = Fake::default();
    let ran = separate(&backend, dir.path(), &[], &[text(&missing)]);
    assert_eq!(ran.code, 2);
    assert_eq!(backend.loads.get(), 0);
}

#[test]
fn stems_filter_writes_only_the_named_stem() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    let ran = separate(
        &Fake::default(),
        dir.path(),
        &[],
        &[text(&a), "--stems", "vocals"],
    );
    assert_eq!(ran.code, 0);
    let mut written: Vec<_> = std::fs::read_dir(dir.path().join("out"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    written.sort();
    assert_eq!(written, ["a.sstem.json", "a.vocals.wav"]);
}

#[test]
fn progress_rises_to_one_and_each_input_ends_with_done() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (song(dir.path(), "a.wav"), song(dir.path(), "b.wav"));
    let ran = separate(&Fake::default(), dir.path(), &[], &[text(&a), text(&b)]);
    assert_eq!(ran.code, 0);
    for input in 0..2 {
        let events: Vec<&Value> = ran.events.iter().filter(|e| e["input"] == input).collect();
        let (done, progress) = events.split_last().unwrap();
        assert_eq!(done["event"], "done");
        assert_eq!(done["status"], "ok");
        let fractions: Vec<f64> = progress
            .iter()
            .map(|e| {
                assert_eq!(e["event"], "progress");
                e["fraction"].as_f64().unwrap()
            })
            .collect();
        assert!(fractions.windows(2).all(|w| w[0] < w[1]), "{fractions:?}");
        assert_eq!(fractions.last(), Some(&1.0));
    }
}

#[test]
fn a_glob_with_no_match_is_an_input_failure() {
    let dir = TempDir::new().unwrap();
    let pattern = dir.path().join("*.flac");
    let ran = separate(&Fake::default(), dir.path(), &[], &[text(&pattern)]);
    assert_eq!(ran.code, 2);
    assert_eq!(ran.report["status"], "failed");
    assert_eq!(ran.report["results"][0]["error"]["kind"], "input");
}

#[test]
fn inputs_with_one_base_name_do_not_overwrite_each_other() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join("x")).unwrap();
    std::fs::create_dir(dir.path().join("y")).unwrap();
    let a = song(&dir.path().join("x"), "song.wav");
    let b = song(&dir.path().join("y"), "song.wav");
    let ran = separate(&Fake::default(), dir.path(), &[], &[text(&a), text(&b)]);
    assert_eq!(ran.code, 0);
    assert!(dir.path().join("out/song.vocals.wav").is_file());
    assert!(dir.path().join("out/song (2).vocals.wav").is_file());
}

#[test]
fn an_unwritable_out_dir_is_an_output_failure() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    std::fs::write(dir.path().join("out"), b"a file, not a directory").unwrap();
    let ran = separate(&Fake::default(), dir.path(), &[], &[text(&a)]);
    assert_eq!(ran.code, 8);
    assert_eq!(ran.report["results"][0]["error"]["kind"], "output");
}

/// Runs `args` once to fill `<dir>/out`, then again with a fresh backend whose load count the caller checks.
fn rerun(dir: &Path, args: &[&str]) -> (Ran, usize) {
    let backend = Fake::default();
    let ran = separate(&backend, dir, &[], args);
    assert_eq!(ran.code, 0);
    (ran, backend.loads.get())
}

fn assert_separated(dir: &Path, args: &[&str]) {
    let (ran, loads) = rerun(dir, args);
    assert_eq!(ran.report["results"][0]["cached"], false);
    assert_eq!(loads, 1);
}

fn assert_cached(dir: &Path, args: &[&str]) {
    let (ran, loads) = rerun(dir, args);
    assert_eq!(ran.report["results"][0]["cached"], true);
    assert_eq!(loads, 0);
}

#[test]
fn a_second_run_is_cached_and_never_loads_the_model() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    let (first, _) = rerun(dir.path(), &[text(&a)]);
    let (second, loads) = rerun(dir.path(), &[text(&a)]);
    assert_eq!(loads, 0);
    let (first, second) = (&first.report["results"][0], &second.report["results"][0]);
    assert_eq!(second["cached"], true);
    assert_eq!(second["stems"], first["stems"]);
    assert_eq!(second["sidecar"], first["sidecar"]);
    assert!(dir.path().join("out/a.sstem.json").is_file());
}

#[test]
fn stdin_is_cached_by_its_bytes() {
    let dir = TempDir::new().unwrap();
    let ran = separate(&Fake::default(), dir.path(), &wav_bytes(), &["-"]);
    assert_eq!(ran.code, 0);
    let backend = Fake::default();
    let ran = separate(&backend, dir.path(), &wav_bytes(), &["-"]);
    assert_eq!(ran.report["results"][0]["cached"], true);
    assert_eq!(backend.loads.get(), 0);
}

#[test]
fn another_format_reruns() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a)]);
    assert_separated(dir.path(), &[text(&a), "--format", "flac"]);
}

#[test]
fn no_normalize_reruns_and_keeps_the_level() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&a, spec).unwrap();
    for i in 0..1_400 {
        writer.write_sample((i as f32 * 0.05).sin()).unwrap();
    }
    writer.finalize().unwrap();
    let vocals_peak = || {
        hound::WavReader::open(dir.path().join("out/a.vocals.wav"))
            .unwrap()
            .samples::<f32>()
            .fold(0.0f32, |peak, x| peak.max(x.unwrap().abs()))
    };

    assert_separated(dir.path(), &[text(&a)]);
    assert!((vocals_peak() - 0.9).abs() < 1e-3, "{}", vocals_peak());
    assert_separated(dir.path(), &[text(&a), "--no-normalize"]);
    assert!((vocals_peak() - 1.0).abs() < 1e-3, "{}", vocals_peak());
    assert_cached(dir.path(), &[text(&a), "--no-normalize"]);
}

#[test]
fn another_vr_setting_reruns() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    let run = ["--model", "UVR-DeNoise-Lite", text(&a)];
    assert_separated(dir.path(), &run);
    assert_cached(dir.path(), &run);
    for flag in ["--aggression=-5", "--window=512", "--tta", "--post-process"] {
        let changed = [&run[..], &[flag]].concat();
        assert_separated(dir.path(), &changed);
        assert_cached(dir.path(), &changed);
    }
}

#[test]
fn another_stems_filter_reruns() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a)]);
    assert_separated(dir.path(), &[text(&a), "--stems", "vocals"]);
}

#[test]
fn changed_input_bytes_rerun() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a)]);
    let mut bytes = wav_bytes();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(&a, bytes).unwrap();
    assert_separated(dir.path(), &[text(&a)]);
}

#[test]
fn a_deleted_stem_reruns() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a)]);
    std::fs::remove_file(dir.path().join("out/a.instrumental.wav")).unwrap();
    assert_separated(dir.path(), &[text(&a)]);
}

#[test]
fn force_reruns() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a)]);
    assert_separated(dir.path(), &[text(&a), "--force"]);
}

#[test]
fn a_renamed_copy_with_the_same_base_name_is_cached() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a)]);
    let moved = dir.path().join("moved");
    std::fs::create_dir(&moved).unwrap();
    let copy = moved.join("a.audio");
    std::fs::rename(&a, &copy).unwrap();
    assert_cached(dir.path(), &[text(&copy)]);
}

#[test]
fn auto_precision_accepts_outputs_made_with_an_explicit_one() {
    let dir = TempDir::new().unwrap();
    let a = song(dir.path(), "a.wav");
    assert_separated(dir.path(), &[text(&a), "--precision", "fp32"]);
    assert_cached(dir.path(), &[text(&a)]);
    assert_separated(dir.path(), &[text(&a), "--precision", "fp16"]);
}

#[test]
fn a_cached_input_succeeds_after_the_load_has_failed() {
    let dir = TempDir::new().unwrap();
    let (a, b) = (song(dir.path(), "a.wav"), song(dir.path(), "b.wav"));
    assert_separated(dir.path(), &[text(&b)]);
    let backend = Fake {
        out_of_memory: true,
        ..Fake::default()
    };
    let ran = separate(&backend, dir.path(), &[], &[text(&a), text(&b)]);
    assert_eq!(ran.code, 7);
    assert_eq!(ran.report["results"][0]["error"]["kind"], "out_of_memory");
    assert_eq!(ran.report["results"][1]["cached"], true);
}

#[test]
fn a_url_is_named_from_its_title_and_reports_its_source() {
    let dir = TempDir::new().unwrap();
    let url = "https://fake.test/song";
    let ran = separate(&Fake::default(), dir.path(), &[], &[url]);
    assert_eq!(ran.code, 0);
    let result = &ran.report["results"][0];
    assert_eq!(result["input"], url);
    assert_eq!(result["source"]["url"], url);
    assert_eq!(result["source"]["title"], "a/b: c?");
    assert_eq!(result["source"]["duration"], 1.5);
    assert!(dir.path().join("out/a_b_ c_.vocals.wav").is_file());
    assert_cached(dir.path(), &[url]);
}

#[test]
fn a_source_failure_fails_that_input_and_the_batch_continues() {
    let dir = TempDir::new().unwrap();
    let ran = separate(
        &Fake::default(),
        dir.path(),
        &[],
        &["https://fake.test/broken", "https://fake.test/song"],
    );
    assert_eq!(ran.code, 7);
    assert_eq!(ran.report["results"][0]["error"]["code"], 6);
    assert_eq!(ran.report["results"][0]["error"]["kind"], "source");
    assert_eq!(ran.report["results"][1]["status"], "ok");
}

#[test]
fn two_urls_resolve_yt_dlp_once() {
    let dir = TempDir::new().unwrap();
    let backend = Fake::default();
    let ran = separate(
        &backend,
        dir.path(),
        &[],
        &["https://fake.test/one", "https://fake.test/two"],
    );
    assert_eq!(ran.code, 0);
    assert_eq!(backend.resolves.get(), 1);
    assert!(dir.path().join("out/a_b_ c_.vocals.wav").is_file());
    assert!(dir.path().join("out/a_b_ c_ (2).vocals.wav").is_file());
}

/// Network and real models: the built binary on "Me at the zoo" (19 s, CC BY 3.0),
/// with the model and yt-dlp from `$SSTEM_SCRATCH/cache`, on the CPU.
/// `cargo test -p sstem --test separate -- --ignored a_real_url`
#[test]
#[ignore = "needs the network and models in $SSTEM_SCRATCH/cache"]
fn a_real_url_is_separated_by_the_binary() {
    const URL: &str = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
    let Some(cache) = std::env::var_os("SSTEM_SCRATCH").map(|s| Path::new(&s).join("cache")) else {
        eprintln!("skip: SSTEM_SCRATCH is not set");
        return;
    };
    if !cache.join("models").is_dir() {
        eprintln!("skip: no models under {}", cache.display());
        return;
    }
    let dir = TempDir::new().unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_sstem"))
        .env("SSTEM_CACHE", &cache)
        .env_remove("ORT_DYLIB_PATH")
        .args(["separate", URL, "--device", "cpu", "--out"])
        .arg(dir.path())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let result = &report["results"][0];
    assert_eq!(result["source"]["url"], URL);
    assert!(!result["source"]["title"].as_str().unwrap().is_empty());
    assert!(stem_paths(result).iter().all(|p| p.is_file()));
}
