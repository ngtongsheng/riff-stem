//! Loop 1 spike (task 06): separates the eval clip with `riff-stem-dsp` + `riff-stem-engine` and prints one JSON
//! line with timings, device, VRAM and quality against the PyTorch reference and MUSDB ground truth.
//!
//! ```text
//! riff-stem-spike --model <onnx> --device <cuda|directml|coreml|cpu> --input scratch/eval/mix.wav --out <dir>
//!                 [--reference scratch/ref/cuda] [--truth <dir with vocals.wav, accompaniment.wav, offsets.json>]
//!                 [--runs 3] [--label <row name>]
//! riff-stem-spike report <results.jsonl>   # markdown table of the JSON lines
//! ```
//!
//! Mirrors audio-separator 0.49.1 around the chunk loop (task 02 findings): the mix is peak-normalised to 0.9 only
//! when its peak is above 0.9, instrumental = mix - vocals, and each output stem is normalised the same way.

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use ndarray::ArrayView4;
use riff_stem_dsp::{Chunker, SpecChunk, Stft, hann_periodic};
use riff_stem_engine::{Device, Engine, Options, init};
use serde_json::{Value, json};

type AnyResult<T> = Result<T, Box<dyn Error>>;

const SAMPLE_RATE: u32 = 44_100;
/// Model yaml `audio.n_fft`; hop, frames per chunk, overlap and batch come from the reference timing.json (D4).
const N_FFT: usize = 2048;
const PEAK: f32 = 0.9;
const VRAM_POLL: Duration = Duration::from_millis(200);

/// Planar stereo audio.
type Stereo = [Vec<f32>; 2];

struct Args {
    model: PathBuf,
    device: Device,
    input: PathBuf,
    out: PathBuf,
    reference: PathBuf,
    truth: Option<PathBuf>,
    runs: usize,
    label: Option<String>,
}

fn main() {
    if let Err(error) = run() {
        let mut message = format!("error: {error}");
        let mut source = error.source();
        while let Some(cause) = source {
            message.push_str(&format!("\n  caused by: {cause}"));
            source = cause.source();
        }
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn run() -> AnyResult<()> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.first().map(String::as_str) == Some("report") {
        let path = argv
            .get(1)
            .ok_or("usage: riff-stem-spike report <results.jsonl>")?;
        print!("{}", report(&fs::read_to_string(path)?)?);
        return Ok(());
    }
    let args = parse_args(&argv)?;
    let result = benchmark(&args)?;
    let line = serde_json::to_string(&result)?;
    fs::write(args.out.join("result.json"), &line)?;
    println!("{line}");
    Ok(())
}

fn parse_args(argv: &[String]) -> AnyResult<Args> {
    let mut model = None;
    let mut device = None;
    let mut input = None;
    let mut out = None;
    let mut reference = PathBuf::from("scratch/ref/cuda");
    let mut truth = None;
    let mut runs = 3;
    let mut label = None;
    let mut iter = argv.iter();
    while let Some(flag) = iter.next() {
        let value = iter.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--model" => model = Some(PathBuf::from(value)),
            "--device" => device = Some(parse_device(value)?),
            "--input" => input = Some(PathBuf::from(value)),
            "--out" => out = Some(PathBuf::from(value)),
            "--reference" => reference = PathBuf::from(value),
            "--truth" => truth = Some(PathBuf::from(value)),
            "--runs" => runs = value.parse()?,
            "--label" => label = Some(value.clone()),
            other => return Err(format!("unknown flag {other}").into()),
        }
    }
    let input: PathBuf = input.ok_or("--input is required")?;
    // Ground truth sits next to the eval mix (task 02 layout) unless given.
    let truth = truth.or_else(|| input.parent().map(Path::to_path_buf));
    if runs == 0 {
        return Err("--runs must be at least 1".into());
    }
    Ok(Args {
        model: model.ok_or("--model is required")?,
        device: device.ok_or("--device is required")?,
        input,
        out: out.ok_or("--out is required")?,
        reference,
        truth,
        runs,
        label,
    })
}

fn parse_device(name: &str) -> AnyResult<Device> {
    match name.to_ascii_lowercase().as_str() {
        "cuda" => Ok(Device::Cuda),
        "directml" | "dml" => Ok(Device::DirectMl),
        "coreml" => Ok(Device::CoreMl),
        "cpu" => Ok(Device::Cpu),
        other => Err(format!("unknown device {other}").into()),
    }
}

/// Chunking settings the PyTorch reference ran with (`settings` in its timing.json).
struct ReferenceRun {
    hop: usize,
    dim_t: usize,
    num_overlap: usize,
    batch_size: usize,
    warm_demix_s: f64,
}

fn read_reference_run(dir: &Path) -> AnyResult<ReferenceRun> {
    let timing: Value = serde_json::from_str(&fs::read_to_string(dir.join("timing.json"))?)?;
    let setting = |key: &str| -> AnyResult<usize> {
        timing["settings"][key]
            .as_u64()
            .map(|v| v as usize)
            .ok_or_else(|| format!("timing.json settings.{key} missing").into())
    };
    let dim_t = setting("dim_t")?;
    Ok(ReferenceRun {
        hop: setting("chunk_size")? / (dim_t - 1),
        dim_t,
        num_overlap: setting("num_overlap")?,
        batch_size: setting("batch_size")?,
        warm_demix_s: timing["timing_s"]["demix_warm_median"]
            .as_f64()
            .ok_or("timing.json timing_s.demix_warm_median missing")?,
    })
}

fn benchmark(args: &Args) -> AnyResult<Value> {
    fs::create_dir_all(&args.out)?;
    let reference = read_reference_run(&args.reference)?;
    let stft = Stft::new(N_FFT, reference.hop, hann_periodic(N_FFT))?;
    let mut chunker = Chunker::new(
        stft,
        reference.dim_t,
        reference.num_overlap,
        reference.batch_size,
    )?;

    let vram = (args.device != Device::Cpu).then(VramSampler::start);

    let mut mix = read_wav(&args.input)?;
    normalise_peak(&mut mix);
    let seconds = mix[0].len() as f64 / f64::from(SAMPLE_RATE);

    // CUDA libraries come from PATH here (scripts/gpu.sh adds scratch/cuda-libs); the runtime manages them for the CLI.
    let ort_dylib = std::env::var_os("ORT_DYLIB_PATH")
        .ok_or("set ORT_DYLIB_PATH to the ONNX Runtime library (cargo run -p riff-stem-runtime --example ort-path)")?;
    init(Path::new(&ort_dylib), None)?;

    let started = Instant::now();
    let mut engine = Engine::load(&args.model, args.device, &Options::default())?;
    let load_s = started.elapsed().as_secs_f64();

    let (_, cold_demix_s) = timed(|| demix(&mut chunker, &mut engine, &mix))?;
    let mut warm = Vec::with_capacity(args.runs);
    for _ in 0..args.runs {
        warm.push(timed(|| demix(&mut chunker, &mut engine, &mix))?.1);
    }
    let warm_median = median(&warm);

    // Full pipeline, warm: read, normalise, demix, normalise, write (audio-separator's separate(file) boundary).
    let started = Instant::now();
    let mut mix = read_wav(&args.input)?;
    normalise_peak(&mut mix);
    let [mut vocals, mut instrumental] = demix(&mut chunker, &mut engine, &mix)?;
    normalise_peak(&mut vocals);
    normalise_peak(&mut instrumental);
    write_wav(&args.out.join("vocals.wav"), &vocals)?;
    write_wav(&args.out.join("instrumental.wav"), &instrumental)?;
    let pipeline_s = started.elapsed().as_secs_f64();

    let vram = vram.map(VramSampler::stop);
    let precision = if args.model.to_string_lossy().contains("fp16") {
        "fp16"
    } else {
        "fp32"
    };
    let label = args
        .label
        .clone()
        .unwrap_or_else(|| format!("{} {precision}", engine.active_device()));
    let ref_vocals = read_wav(&args.reference.join("vocals.wav"))?;
    let ref_instrumental = read_wav(&args.reference.join("instrumental.wav"))?;
    let sdr = match &args.truth {
        Some(dir) if dir.join("offsets.json").exists() => {
            Some(truth_sdr(dir, &vocals, &instrumental)?)
        }
        _ => None,
    };

    Ok(json!({
        "label": label,
        "model": args.model.to_string_lossy(),
        "precision": precision,
        "device": engine.active_device().name(),
        "cpu_threads": thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
        "clip_seconds": seconds,
        "settings": {
            "n_fft": N_FFT,
            "hop": reference.hop,
            "dim_t": reference.dim_t,
            "num_overlap": reference.num_overlap,
            "batch_size": reference.batch_size,
            "tf32": Options::default().tf32,
        },
        "timing_s": {
            "model_load": load_s,
            "demix_cold_first_call": cold_demix_s,
            "cold_total_load_plus_first_demix": load_s + cold_demix_s,
            "demix_warm_runs": warm,
            "demix_warm_median": warm_median,
            "pipeline_file_warm": pipeline_s,
        },
        "realtime_factor_warm_demix": seconds / warm_median,
        "pytorch_cuda_warm_demix_s": reference.warm_demix_s,
        "warm_ratio_vs_pytorch_cuda": warm_median / reference.warm_demix_s,
        "snr_vs_reference_db": {
            "vocals": snr_db(&ref_vocals, &vocals)?,
            "instrumental": snr_db(&ref_instrumental, &instrumental)?,
        },
        "sdr_vs_truth_db": sdr,
        "vram_mib": vram,
    }))
}

/// One demix call: chunk loop with STFT, network and iSTFT, then instrumental = mix - vocals (the reference's
/// `demix()` boundary, D4). Returns `[vocals, instrumental]`.
fn demix(chunker: &mut Chunker, engine: &mut Engine, mix: &Stereo) -> AnyResult<[Stereo; 2]> {
    let len = mix[0].len();
    // The fixed-shape graph (D5) cannot take the short chunk a sub-chunk input yields, so pad it with silence.
    let padded: Stereo;
    let input = if len < chunker.chunk_size() {
        padded = mix.clone().map(|mut c| {
            c.resize(chunker.chunk_size(), 0.0);
            c
        });
        &padded
    } else {
        mix
    };
    let channels: Vec<&[f32]> = input.iter().map(Vec::as_slice).collect();
    let out = chunker.run(&channels, |spec| network(engine, spec))?;
    let vocals: Stereo = [out[0][..len].to_vec(), out[1][..len].to_vec()];
    let instrumental: Stereo =
        [0, 1].map(|c| mix[c].iter().zip(&vocals[c]).map(|(m, v)| m - v).collect());
    Ok([vocals, instrumental])
}

fn network(engine: &mut Engine, spec: &SpecChunk) -> riff_stem_dsp::Result<SpecChunk> {
    let wrap = |e: Box<dyn Error + Send + Sync>| riff_stem_dsp::Error::Network(e);
    let view =
        ArrayView4::from_shape(spec.shape(), spec.as_slice()).map_err(|e| wrap(Box::new(e)))?;
    let out = engine.run(view).map_err(|e| wrap(Box::new(e)))?;
    let [batch, rows, frames, _] = [
        out.shape()[0],
        out.shape()[1],
        out.shape()[2],
        out.shape()[3],
    ];
    // Engine::run returns an owned standard-layout array, so the raw buffer is in row-major order.
    let (data, _) = out.into_raw_vec_and_offset();
    SpecChunk::from_vec(batch, rows, frames, data)
}

fn timed<T>(f: impl FnOnce() -> AnyResult<T>) -> AnyResult<(T, f64)> {
    let started = Instant::now();
    let value = f()?;
    Ok((value, started.elapsed().as_secs_f64()))
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    }
}

/// audio-separator's `spec_utils.normalize(max_peak=0.9)`: scale down only when the peak is above 0.9.
fn normalise_peak(audio: &mut Stereo) {
    let peak = audio.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > PEAK {
        let gain = PEAK / peak;
        audio.iter_mut().flatten().for_each(|x| *x *= gain);
    }
}

/// D4: 10*log10(sum(ref^2) / sum((ref - est)^2)) over both channels.
fn snr_db(reference: &Stereo, estimate: &Stereo) -> AnyResult<f64> {
    snr_range(reference, estimate, 0, reference[0].len())
}

fn snr_range(reference: &Stereo, estimate: &Stereo, start: usize, end: usize) -> AnyResult<f64> {
    if reference[0].len() != estimate[0].len() {
        return Err(format!(
            "length mismatch: reference {} vs estimate {} samples",
            reference[0].len(),
            estimate[0].len()
        )
        .into());
    }
    let (mut signal, mut noise) = (0.0f64, 0.0f64);
    for (r, e) in reference.iter().zip(estimate) {
        for (&r, &e) in r[start..end].iter().zip(&e[start..end]) {
            let (r, e) = (f64::from(r), f64::from(e));
            signal += r * r;
            noise += (r - e) * (r - e);
        }
    }
    Ok(10.0 * (signal / noise.max(1e-300)).log10())
}

/// Median per-track SDR against MUSDB ground truth (`tools/reference/metrics.py`), skipping silent reference tracks.
fn truth_sdr(dir: &Path, vocals: &Stereo, instrumental: &Stereo) -> AnyResult<Value> {
    let offsets: Value = serde_json::from_str(&fs::read_to_string(dir.join("offsets.json"))?)?;
    let tracks: Vec<(usize, usize)> = offsets["tracks"]
        .as_array()
        .ok_or("offsets.json has no tracks")?
        .iter()
        .map(|t| {
            let field = |k: &str| {
                t[k].as_u64()
                    .map(|v| v as usize)
                    .ok_or("offsets.json track field missing")
            };
            Ok((field("start")?, field("end")?))
        })
        .collect::<Result<_, &str>>()?;
    let stem = |truth: &str, estimate: &Stereo| -> AnyResult<Value> {
        let truth = read_wav(&dir.join(truth))?;
        let mut scores = Vec::new();
        let mut skipped = 0;
        for &(start, end) in &tracks {
            if truth
                .iter()
                .all(|c| c[start..end].iter().all(|&x| x == 0.0))
            {
                skipped += 1;
                continue;
            }
            scores.push(snr_range(&truth, estimate, start, end)?);
        }
        Ok(json!({
            "median": (!scores.is_empty()).then(|| median(&scores)),
            "tracks_skipped": skipped,
        }))
    };
    Ok(json!({
        "vocals": stem("vocals.wav", vocals)?,
        "instrumental": stem("accompaniment.wav", instrumental)?,
    }))
}

fn read_wav(path: &Path) -> AnyResult<Stereo> {
    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = reader.spec();
    if spec.sample_rate != SAMPLE_RATE || spec.channels != 2 {
        return Err(format!(
            "{}: need 44.1 kHz stereo, got {} Hz x {}",
            path.display(),
            spec.sample_rate,
            spec.channels
        )
        .into());
    }
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|s| s as f32 / scale))
                .collect::<Result<_, _>>()?
        }
    };
    Ok([0, 1].map(|c| interleaved.iter().skip(c).step_by(2).copied().collect()))
}

fn write_wav(path: &Path, audio: &Stereo) -> AnyResult<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for (l, r) in audio[0].iter().zip(&audio[1]) {
        writer.write_sample(*l)?;
        writer.write_sample(*r)?;
    }
    writer.finalize()?;
    Ok(())
}

/// Whole-GPU `memory.used` from nvidia-smi, sampled on a thread: baseline before the model loads and the peak.
struct VramSampler {
    baseline: Option<u64>,
    stop: Arc<AtomicBool>,
    thread: thread::JoinHandle<Option<u64>>,
}

impl VramSampler {
    fn start() -> Self {
        let baseline = query_vram_mib();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let mut peak = None;
            while !flag.load(Ordering::Relaxed) {
                if let Some(used) = query_vram_mib() {
                    peak = Some(peak.map_or(used, |p: u64| p.max(used)));
                }
                thread::sleep(VRAM_POLL);
            }
            peak
        });
        Self {
            baseline,
            stop,
            thread,
        }
    }

    fn stop(self) -> Value {
        self.stop.store(true, Ordering::Relaxed);
        let peak = self.thread.join().ok().flatten();
        json!({
            "baseline": self.baseline,
            "peak": peak,
            "peak_over_baseline": peak.zip(self.baseline).map(|(p, b)| p.saturating_sub(b)),
        })
    }
}

/// `None` when nvidia-smi is missing or fails (non-NVIDIA GPU): VRAM is then not reported.
fn query_vram_mib() -> Option<u64> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=memory.used",
            "--format=csv,noheader,nounits",
            "-i",
            "0",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// Markdown table of result lines, one row per line.
fn report(jsonl: &str) -> AnyResult<String> {
    let mut table = String::from(
        "| Row | Warm demix (median of 3) | vs PyTorch CUDA | Cold (load + first) | Full pipeline (warm) | RTF | \
         SNR vs PyTorch vocals / instr | SDR vs truth vocals / instr | VRAM peak over idle |\n\
         |---|---|---|---|---|---|---|---|---|\n",
    );
    for line in jsonl.lines().filter(|l| !l.trim().is_empty()) {
        let r: Value = serde_json::from_str(line)?;
        let num = |v: &Value| v.as_f64().map_or("n/a".to_string(), |x| format!("{x:.2}"));
        let t = &r["timing_s"];
        let vram = r["vram_mib"]["peak_over_baseline"]
            .as_u64()
            .map_or("n/a".to_string(), |v| format!("{v} MiB"));
        table.push_str(&format!(
            "| {} | {} s | {}x | {} s | {} s | {} | {} / {} dB | {} / {} dB | {} |\n",
            r["label"].as_str().unwrap_or("?"),
            num(&t["demix_warm_median"]),
            num(&r["warm_ratio_vs_pytorch_cuda"]),
            num(&t["cold_total_load_plus_first_demix"]),
            num(&t["pipeline_file_warm"]),
            num(&r["realtime_factor_warm_demix"]),
            num(&r["snr_vs_reference_db"]["vocals"]),
            num(&r["snr_vs_reference_db"]["instrumental"]),
            format_sdr(&r["sdr_vs_truth_db"]["vocals"]["median"]),
            format_sdr(&r["sdr_vs_truth_db"]["instrumental"]["median"]),
            vram,
        ));
    }
    Ok(table)
}

/// SDR gets three decimals: the fp16 decision (P7) compares differences under 0.1 dB.
fn format_sdr(v: &Value) -> String {
    v.as_f64().map_or("n/a".to_string(), |x| format!("{x:.3}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo(left: &[f32], right: &[f32]) -> Stereo {
        [left.to_vec(), right.to_vec()]
    }

    #[test]
    fn normalise_scales_only_above_threshold() {
        let mut loud = stereo(&[1.8, -0.9], &[0.45, 0.0]);
        normalise_peak(&mut loud);
        assert_eq!(loud, stereo(&[0.9, -0.45], &[0.225, 0.0]));
        let mut quiet = stereo(&[0.5, -0.9], &[0.1, 0.0]);
        normalise_peak(&mut quiet);
        assert_eq!(quiet, stereo(&[0.5, -0.9], &[0.1, 0.0]));
    }

    #[test]
    fn snr_matches_definition() {
        let reference = stereo(&[1.0, 0.0], &[0.0, 1.0]);
        let estimate = stereo(&[0.9, 0.0], &[0.0, 1.1]);
        // signal 2, noise 0.02: 20 dB.
        assert!((snr_db(&reference, &estimate).unwrap() - 20.0).abs() < 1e-5);
    }

    #[test]
    fn median_of_even_and_odd() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
    }
}
