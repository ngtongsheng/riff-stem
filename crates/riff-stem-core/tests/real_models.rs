//! Real-model parity, OOM retry and benchmark through the public API (L2 #07). Every test is ignored: they need the
//! model files and references in `$RIFF_STEM_SCRATCH` (default `<repo>/scratch`), most need the RTX desktop, and they
//! skip with a note when the assets are absent. Run:
//! `bash scripts/gpu.sh cargo test --release -p riff-stem-core --test real_models -- --ignored --nocapture`.
//!
//! Tests share one GPU and one process-wide ONNX Runtime, so they run one at a time, and the first one loads the CUDA
//! ONNX Runtime set (it also carries the CPU provider) before any CPU test can load the base set.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use riff_stem_core::audio::{Pcm, load_path};
use riff_stem_core::{
    Cache, CancellationToken, Device, DeviceRequest, EngineError, Host, Network, Options,
    Precision, Separator, SpecChunk, StemAudio,
};
use riff_stem_runtime::{Loaded, Registry};

const MEL: &str = "mel-roformer-vocals";
const FAST: &str = "mdx-kuielab-a-vocals";

/// The spike's warm full-pipeline times on the 68.03 s eval clip (docs/spike.md) and the allowed slowdown.
const SPIKE_FP16_S: f64 = 3.39;
const SPIKE_FP32_S: f64 = 6.73;
const SLOWDOWN: f64 = 1.10;

/// Reference stems under `ref/`, vocals then instrumental. MDX-Net's come from audio-separator's file path (16-bit
/// WAV), which is what core mirrors (docs/decisions.md).
const MEL_REFERENCE: [&str; 2] = ["cpu/vocals.wav", "cpu/instrumental.wav"];
const FAST_REFERENCE: [&str; 2] = [
    "mdx-kuielab-a-vocals/file-pipeline/mix_(Vocals)_kuielab_a_vocals.wav",
    "mdx-kuielab-a-vocals/file-pipeline/mix_(Instrumental)_kuielab_a_vocals.wav",
];

/// Largest median SDR loss an fp16 file may have against fp32 and still ship (L5 D5).
const FP16_MAX_SDR_LOSS_DB: f64 = 0.1;

static SERIAL: Mutex<()> = Mutex::new(());
static PRIME_CUDA: Once = Once::new();

/// What every test needs: exclusive use of the GPU and process, the shared scratch and the cache inside it.
struct Run {
    _exclusive: MutexGuard<'static, ()>,
    scratch: PathBuf,
    cache: Cache,
}

impl Run {
    fn mix(&self) -> PathBuf {
        self.scratch.join("eval/mix.wav")
    }
}

fn scratch_dir() -> PathBuf {
    std::env::var_os("RIFF_STEM_SCRATCH").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scratch"),
        PathBuf::from,
    )
}

/// `None` (with a note) when an asset is missing. Plants the model files into the cache by hard link, and loads
/// the CUDA ONNX Runtime set first when there is a GPU.
fn setup() -> Option<Run> {
    let exclusive = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let scratch = scratch_dir();
    let models = scratch.join("models");
    let needed = [
        scratch.join("eval/mix.wav"),
        scratch.join("ref").join(MEL_REFERENCE[0]),
        scratch.join("ref").join(MEL_REFERENCE[1]),
        scratch.join("ref").join(FAST_REFERENCE[0]),
        scratch.join("ref").join(FAST_REFERENCE[1]),
        models.join("mel-roformer-vocals.fp16.onnx"),
        models.join("mel-roformer-vocals.fp32.onnx"),
        models.join("mdx-kuielab-a-vocals.fp16.onnx"),
        models.join("mdx-kuielab-a-vocals.fp32.onnx"),
    ];
    let missing: Vec<_> = needed.iter().filter(|p| !p.is_file()).collect();
    if !missing.is_empty() {
        println!(
            "skipped: missing {missing:?}; see ~/friday/docs/8-riff-stem/loops/3-core tasks 01 and 02"
        );
        return None;
    }
    let cache = Cache::new(scratch.join("cache"));
    for id in [MEL, FAST] {
        for precision in [Precision::Fp16, Precision::Fp32] {
            let file = format!("{id}.{precision}.onnx");
            plant(&cache, id, &file, &models.join(&file));
        }
    }
    prime_cuda(&cache);
    Some(Run {
        _exclusive: exclusive,
        scratch,
        cache,
    })
}

/// A model file in the cache's `models/<id>/<file>` by hard link (copy across volumes), kept when already there.
fn plant(cache: &Cache, id: &str, file: &str, source: &Path) {
    let dir = cache.models().join(id);
    fs::create_dir_all(&dir).unwrap();
    let target = dir.join(file);
    let size = fs::metadata(source).unwrap().len();
    if fs::metadata(&target).is_ok_and(|m| m.len() == size) {
        return;
    }
    let _ = fs::remove_file(&target);
    if fs::hard_link(source, &target).is_err() {
        fs::copy(source, &target).unwrap();
    }
}

/// Loads and drops a CUDA session so ONNX Runtime comes from the CUDA set; a CPU load in this process then reuses
/// it. Without a CUDA GPU nothing happens and the base set loads on the first CPU load.
fn prime_cuda(cache: &Cache) {
    PRIME_CUDA.call_once(|| {
        let host = Host::detect().unwrap();
        if host.gpu.is_err() {
            return;
        }
        host.load(
            cache,
            MEL,
            Some(Precision::Fp16),
            DeviceRequest::Forced(Device::Cuda),
            None,
            &mut |_| {},
        )
        .unwrap_or_else(|e| panic!("cannot load the CUDA session: {e}"));
    });
}

/// The machine's host, or `None` (with a note) when a CUDA test has no GPU.
fn cuda_host() -> Option<Host> {
    let host = Host::detect().unwrap();
    if let Err(reason) = &host.gpu {
        println!("skipped: no CUDA GPU ({reason})");
        return None;
    }
    Some(host)
}

/// The embedded registry with the fast model's VRAM estimates made huge, which pins the planned batch to 1: what the
/// per-chunk VRAM measurement needs.
fn batch_one_host() -> Host {
    let mut host = Host::detect().unwrap();
    let mut manifest = include_str!("../../riff-stem-runtime/registry/models.toml").to_owned();
    for file in host.registry.get(FAST).unwrap().files.values() {
        manifest = manifest.replace(
            &format!("vram_per_chunk_mib = {}\n", file.vram_per_chunk_mib),
            "vram_per_chunk_mib = 100000\n",
        );
    }
    host.registry = Registry::parse(&manifest).unwrap();
    host
}

fn options(run: &Run, model: &str, device: Device, precision: Precision) -> Options {
    Options {
        model: model.to_owned(),
        device: DeviceRequest::Forced(device),
        precision: Some(precision),
        cache: Some(run.cache.clone()),
        ..Options::default()
    }
}

fn snr_db(reference: &Pcm, output: &Pcm) -> f64 {
    assert_eq!(reference.frames(), output.frames(), "stem lengths differ");
    let (mut signal, mut noise) = (0.0f64, 0.0f64);
    for (r, o) in reference.channels.iter().zip(&output.channels) {
        for (&r, &o) in r.iter().zip(o) {
            let (r, o) = (f64::from(r), f64::from(o));
            signal += r * r;
            noise += (r - o) * (r - o);
        }
    }
    10.0 * (signal / noise.max(1e-300)).log10()
}

/// Whole-GPU `memory.used` from nvidia-smi on a thread, as the spike measured it: the idle value before the load
/// and the peak after.
struct VramSampler {
    baseline: Option<u64>,
    stop: Arc<AtomicBool>,
    thread: thread::JoinHandle<Option<u64>>,
}

impl VramSampler {
    fn start() -> Self {
        let baseline = vram_used_mib();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let mut peak: Option<u64> = None;
            while !flag.load(Ordering::Relaxed) {
                if let Some(used) = vram_used_mib() {
                    peak = Some(peak.map_or(used, |p| p.max(used)));
                }
                thread::sleep(Duration::from_millis(200));
            }
            peak
        });
        Self {
            baseline,
            stop,
            thread,
        }
    }

    /// Peak minus idle, in MiB.
    fn stop(self) -> Option<u64> {
        self.stop.store(true, Ordering::Relaxed);
        let peak = self.thread.join().ok().flatten();
        peak.zip(self.baseline).map(|(p, b)| p.saturating_sub(b))
    }
}

fn vram_used_mib() -> Option<u64> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.used",
            "--format=csv,noheader,nounits",
            "-i",
            "0",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// Separates the eval clip as a file and checks each stem against its reference under `ref/`. Returns the VRAM
/// peak over idle when `vram` is set.
fn check_parity(
    host: &Host,
    options: &Options,
    run: &Run,
    (label, reference, bar): (&str, [&str; 2], f64),
    vram: bool,
) -> Option<u64> {
    let sampler = vram.then(VramSampler::start);
    let loading = Instant::now();
    let mut separator = Separator::load_on(host, options, &mut |_| {}).unwrap();
    let loaded = loading.elapsed();
    let out = tempfile::tempdir().unwrap();
    let running = Instant::now();
    let cancel = CancellationToken::new();
    separator
        .separate_file(&run.mix(), out.path(), &mut |_| {}, &cancel)
        .unwrap();
    let separated = running.elapsed();
    let vram = sampler.and_then(VramSampler::stop);
    println!(
        "{label}: load {loaded:.2?}, separate_file {separated:.2?}, batch {}, VRAM over idle {vram:?} MiB",
        separator.batch()
    );
    let mut failed = Vec::new();
    for (stem, reference) in ["vocals", "instrumental"].into_iter().zip(reference) {
        let got = load_path(&out.path().join(format!("mix.{stem}.wav"))).unwrap();
        let want = load_path(&run.scratch.join("ref").join(reference)).unwrap();
        let db = snr_db(&want, &got);
        println!("{label}: {stem} SNR {db:.2} dB (bar {bar} dB)");
        if db < bar {
            failed.push(format!("{stem} {db:.2} dB"));
        }
    }
    assert!(failed.is_empty(), "{label} below {bar} dB: {failed:?}");
    vram
}

/// One cold call, then the median of three warm `separate_pcm` calls on the eval clip, as the spike timed it.
fn check_speed(host: &Host, options: &Options, run: &Run, label: &str, spike_s: f64) {
    let pcm = load_path(&run.mix()).unwrap();
    let mut separator = Separator::load_on(host, options, &mut |_| {}).unwrap();
    let cancel = CancellationToken::new();
    let mut time = || {
        let started = Instant::now();
        separator.separate_pcm(&pcm, &mut |_| {}, &cancel).unwrap();
        started.elapsed().as_secs_f64()
    };
    let cold = time();
    let mut warm = [time(), time(), time()];
    warm.sort_by(f64::total_cmp);
    let limit = spike_s * SLOWDOWN;
    println!(
        "{label}: cold {cold:.2} s, warm {warm:.2?} s, median {:.2} s, limit {limit:.2} s (spike {spike_s} s), batch {}",
        warm[1],
        separator.batch()
    );
    assert!(
        warm[1] <= limit,
        "{label}: median {:.2} s > {limit:.2} s",
        warm[1]
    );
}

#[test]
#[ignore = "needs the model files and references in the shared scratch"]
fn mel_roformer_cpu_fp32_matches_the_pytorch_cpu_reference() {
    let Some(run) = setup() else { return };
    let host = Host::detect().unwrap();
    let options = options(&run, "best", Device::Cpu, Precision::Fp32);
    check_parity(
        &host,
        &options,
        &run,
        ("mel cpu fp32", MEL_REFERENCE, 80.0),
        false,
    );
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn mel_roformer_cuda_fp32_matches_the_pytorch_cpu_reference() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let options = options(&run, "best", Device::Cuda, Precision::Fp32);
    check_parity(
        &host,
        &options,
        &run,
        ("mel cuda fp32", MEL_REFERENCE, 40.0),
        true,
    );
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn mel_roformer_cuda_fp16_matches_the_pytorch_cpu_reference() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let options = options(&run, "best", Device::Cuda, Precision::Fp16);
    check_parity(
        &host,
        &options,
        &run,
        ("mel cuda fp16", MEL_REFERENCE, 40.0),
        true,
    );
}

#[test]
#[ignore = "needs the model files and references in the shared scratch"]
fn fast_cpu_fp32_matches_the_audio_separator_cpu_reference() {
    let Some(run) = setup() else { return };
    let host = Host::detect().unwrap();
    let options = options(&run, "fast", Device::Cpu, Precision::Fp32);
    check_parity(
        &host,
        &options,
        &run,
        ("fast cpu fp32", FAST_REFERENCE, 60.0),
        false,
    );
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn fast_cuda_fp32_matches_the_audio_separator_cpu_reference() {
    let Some(run) = setup() else { return };
    if cuda_host().is_none() {
        return;
    }
    let options = options(&run, "fast", Device::Cuda, Precision::Fp32);
    check_parity(
        &batch_one_host(),
        &options,
        &run,
        ("fast cuda fp32", FAST_REFERENCE, 40.0),
        true,
    );
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn fast_cuda_fp16_matches_the_audio_separator_cpu_reference() {
    let Some(run) = setup() else { return };
    if cuda_host().is_none() {
        return;
    }
    let options = options(&run, "fast", Device::Cuda, Precision::Fp16);
    check_parity(
        &batch_one_host(),
        &options,
        &run,
        ("fast cuda fp16", FAST_REFERENCE, 40.0),
        true,
    );
}

/// Sample ranges of the eval clip's tracks, from the `"start": n` / `"end": n` lines of `offsets.json`.
fn eval_tracks(run: &Run) -> Vec<(usize, usize)> {
    let json = fs::read_to_string(run.scratch.join("eval/offsets.json")).unwrap();
    let values = |key: &str| -> Vec<usize> {
        json.lines()
            .filter_map(|line| line.trim().strip_prefix(key))
            .map(|value| value.trim_end_matches(',').trim().parse().unwrap())
            .collect()
    };
    values(r#""start":"#)
        .into_iter()
        .zip(values(r#""end":"#))
        .collect()
}

/// Median per-track SDR against ground truth, as `tools/reference/metrics.py` computes it (L1 D4).
fn median_track_sdr_db(truth: &Pcm, estimate: &Pcm, tracks: &[(usize, usize)]) -> f64 {
    let slice = |pcm: &Pcm, (start, end): (usize, usize)| Pcm {
        channels: pcm.channels.each_ref().map(|c| c[start..end].to_vec()),
    };
    let mut scores: Vec<f64> = tracks
        .iter()
        .map(|&track| (slice(truth, track), track))
        .filter(|(reference, _)| reference.channels.iter().flatten().any(|&s| s != 0.0))
        .map(|(reference, track)| snr_db(&reference, &slice(estimate, track)))
        .collect();
    assert!(!scores.is_empty(), "no tracks with a reference stem");
    scores.sort_by(f64::total_cmp);
    let mid = scores.len() / 2;
    if scores.len().is_multiple_of(2) {
        (scores[mid - 1] + scores[mid]) / 2.0
    } else {
        scores[mid]
    }
}

#[test]
#[ignore = "needs the model files, eval clip and a CUDA GPU"]
fn fast_cuda_fp16_loses_less_than_a_tenth_of_a_db_sdr() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let pcm = load_path(&run.mix()).unwrap();
    let tracks = eval_tracks(&run);
    let truth = ["vocals", "accompaniment"]
        .map(|n| load_path(&run.scratch.join(format!("eval/{n}.wav"))).unwrap());
    let [fp32, fp16] = [Precision::Fp32, Precision::Fp16].map(|precision| {
        let options = options(&run, "fast", Device::Cuda, precision);
        let mut separator = Separator::load_on(&host, &options, &mut |_| {}).unwrap();
        let stems = stems_of(
            separator
                .separate_pcm(&pcm, &mut |_| {}, &CancellationToken::new())
                .unwrap(),
        );
        [0, 1].map(|i| median_track_sdr_db(&truth[i], &stems[i], &tracks))
    });
    for (i, stem) in ["vocals", "instrumental"].into_iter().enumerate() {
        let loss = fp32[i] - fp16[i];
        println!(
            "fast {stem}: median SDR fp32 {:.3} dB, fp16 {:.3} dB, loss {loss:.3} dB",
            fp32[i], fp16[i]
        );
        assert!(
            loss < FP16_MAX_SDR_LOSS_DB,
            "{stem}: fp16 loses {loss:.3} dB, gate is {FP16_MAX_SDR_LOSS_DB} dB"
        );
    }
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn fast_cuda_fp32_warm_speed() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let options = options(&run, "fast", Device::Cuda, Precision::Fp32);
    let pcm = load_path(&run.mix()).unwrap();
    let mut separator = Separator::load_on(&host, &options, &mut |_| {}).unwrap();
    let cancel = CancellationToken::new();
    let mut times = Vec::new();
    for _ in 0..4 {
        let started = Instant::now();
        separator.separate_pcm(&pcm, &mut |_| {}, &cancel).unwrap();
        times.push(started.elapsed().as_secs_f64());
    }
    println!(
        "fast cuda fp32: cold {:.2} s, warm {:.2?} s, batch {} (informational)",
        times[0],
        &times[1..],
        separator.batch()
    );
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn warm_cuda_fp16_is_no_slower_than_the_spike() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let options = options(&run, "best", Device::Cuda, Precision::Fp16);
    check_speed(&host, &options, &run, "mel cuda fp16", SPIKE_FP16_S);
}

#[test]
#[ignore = "needs the model files, references and a CUDA GPU"]
fn warm_cuda_fp32_is_no_slower_than_the_spike() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let options = options(&run, "best", Device::Cuda, Precision::Fp32);
    check_speed(&host, &options, &run, "mel cuda fp32", SPIKE_FP32_S);
}

/// The real network, recording each call's batch size and the error text of every failure.
struct Recording {
    inner: Loaded,
    calls: Arc<Mutex<Vec<usize>>>,
    errors: Arc<Mutex<BTreeSet<String>>>,
}

impl Network for Recording {
    fn run(&mut self, batch: &SpecChunk) -> Result<SpecChunk, EngineError> {
        self.calls.lock().unwrap().push(batch.batch());
        let result = self.inner.run(batch);
        if let Err(error) = &result {
            self.errors.lock().unwrap().insert(error.to_string());
        }
        result
    }
}

fn stems_of(stems: Vec<riff_stem_core::Stem>) -> Vec<Pcm> {
    stems
        .into_iter()
        .map(|s| match s.audio {
            StemAudio::Pcm(pcm) => pcm,
            StemAudio::File(path) => panic!("expected PCM, got {}", path.display()),
        })
        .collect()
}

#[test]
#[ignore = "needs the model files and a 16 GB CUDA GPU"]
fn cuda_out_of_memory_retries_down_to_batch_one_with_the_same_output() {
    let Some(run) = setup() else { return };
    let Some(host) = cuda_host() else { return };
    let pcm = load_path(&run.mix()).unwrap();
    let cancel = CancellationToken::new();

    let model = host.registry.by_preset("best").unwrap();
    let load = || {
        host.load(
            &run.cache,
            &model.id,
            Some(Precision::Fp32),
            DeviceRequest::Forced(Device::Cuda),
            None,
            &mut |_| {},
        )
        .unwrap()
    };
    let options = options(&run, "best", Device::Cuda, Precision::Fp32);

    // Baseline: one chunk per call fits.
    let mut separator =
        Separator::with_network(Box::new(load()), &model.chunk, &model.stems, 1, &options).unwrap();
    let baseline = stems_of(separator.separate_pcm(&pcm, &mut |_| {}, &cancel).unwrap());
    drop(separator);

    // 4 fp32 chunks need about 50 GB: the first call must run out of memory, then 2, then 1.
    let loaded = load();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let errors = Arc::new(Mutex::new(BTreeSet::new()));
    let network = Recording {
        inner: loaded,
        calls: Arc::clone(&calls),
        errors: Arc::clone(&errors),
    };
    let mut separator =
        Separator::with_network(Box::new(network), &model.chunk, &model.stems, 4, &options)
            .unwrap();
    let result = separator.separate_pcm(&pcm, &mut |_| {}, &cancel);
    let calls = calls.lock().unwrap().clone();
    let errors = errors.lock().unwrap().clone();
    println!("model call batch sizes: {calls:?}");
    for error in &errors {
        println!("ORT failure message: {error}");
    }
    let retried = stems_of(result.unwrap_or_else(|e| panic!("retry failed: {e}")));

    assert_eq!(calls.first(), Some(&4), "{calls:?}");
    assert!(!errors.is_empty(), "batch 4 did not run out of memory");
    assert_eq!(separator.batch(), 1);
    for (a, b) in baseline.iter().zip(&retried) {
        let db = snr_db(a, b);
        println!("retried vs batch-1 run: {db:.1} dB, identical: {}", a == b);
        assert!(
            db >= 80.0,
            "retried output differs from the batch-1 run: {db:.1} dB"
        );
    }
}
