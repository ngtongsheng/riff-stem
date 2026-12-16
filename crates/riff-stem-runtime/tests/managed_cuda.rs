//! Network + GPU: the runtime fetches ONNX Runtime and the CUDA libraries into a fresh cache and the engine runs on
//! CUDA from them alone. Run through `bash scripts/gpu.sh cargo test -p riff-stem-runtime -- --ignored`.

use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

use ndarray::Array4;
use riff_stem_runtime::{
    Cache, Device, Engine, Event, Options, cuda,
    ort_lib::{self, OrtSet},
};

const TINY_SHAPE: (usize, usize, usize, usize) = (3, 258, 129, 2);

fn repo_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Fetches the CUDA set and libraries once per test binary and loads them: ONNX Runtime is process-wide.
/// The cache is a fixed temp directory, emptied at the start of every run so each run downloads from scratch.
fn init_managed_cuda() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        let root = std::env::temp_dir().join("riff-stem-managed-cuda-test");
        let _ = fs::remove_dir_all(&root);
        let cache = Cache::new(&root);
        let mut events = |event: Event| {
            if let Event::Download { what, done, total } = event
                && done == total
            {
                eprintln!("fetched {what} ({total} bytes)");
            }
        };
        let dylib =
            ort_lib::ensure(&cache, OrtSet::Cuda, &mut events).expect("CUDA ONNX Runtime set");
        let cuda = cuda::ensure(&cache, &mut events).expect("CUDA libraries");
        riff_stem_engine::init(&dylib, Some(cuda)).expect("init from the managed libraries");
    });
}

fn test_batch(shape: (usize, usize, usize, usize)) -> Array4<f32> {
    Array4::from_shape_fn(shape, |(b, f, t, c)| {
        let phase = 0.37 * f as f32 + 0.11 * t as f32 + 1.7 * c as f32 + 0.9 * b as f32;
        phase.sin() + 0.25 * (0.05 * (f * t) as f32).cos()
    })
}

#[test]
#[ignore = "downloads ~1.4 GB and needs an NVIDIA GPU; run through scripts/gpu.sh"]
fn tiny_model_runs_on_managed_cuda_and_cpu_in_one_process() {
    init_managed_cuda();
    let model = repo_path("fixtures/onnx/tiny.onnx");
    let input = test_batch(TINY_SHAPE);

    let mut gpu = Engine::load(&model, Device::Cuda, &Options::default()).expect("load on CUDA");
    assert_eq!(gpu.active_device(), Device::Cuda);
    let on_gpu = gpu.run(input.view()).expect("run on CUDA");

    // The CUDA set's library carries the CPU provider too, so fallback needs no second library (D5).
    let mut cpu = Engine::load(&model, Device::Cpu, &Options::default()).expect("load on CPU");
    let on_cpu = cpu.run(input.view()).expect("run on CPU");

    assert_eq!(on_gpu.dim(), TINY_SHAPE);
    let worst = (&on_gpu - &on_cpu)
        .mapv(f32::abs)
        .fold(0.0_f32, |a, b| a.max(*b));
    assert!(worst < 1e-3, "CUDA differs from CPU by {worst}");
}

// ---- real model, local only (needs scratch/models and scratch/ref; skips with a note when absent) ----

/// Reads a little-endian f32 `.npy` of rank 4 written by numpy (header lengths are version 1 or 2).
fn read_npy(path: PathBuf) -> Array4<f32> {
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(&bytes[..6], b"\x93NUMPY");
    let (header_len, start) = if bytes[6] == 1 {
        (usize::from(u16::from_le_bytes([bytes[8], bytes[9]])), 10)
    } else {
        (
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize,
            12,
        )
    };
    let header = std::str::from_utf8(&bytes[start..start + header_len]).expect("ascii header");
    assert!(
        header.contains("<f4") && header.contains("'fortran_order': False"),
        "{header}"
    );
    let shape_text = header
        .split("'shape': (")
        .nth(1)
        .and_then(|s| s.split(')').next())
        .expect("shape");
    let dims: Vec<usize> = shape_text
        .split(',')
        .filter_map(|d| d.trim().parse().ok())
        .collect();
    let (words, _) = bytes[start + header_len..].as_chunks::<4>();
    let values: Vec<f32> = words.iter().map(|w| f32::from_le_bytes(*w)).collect();
    Array4::from_shape_vec((dims[0], dims[1], dims[2], dims[3]), values)
        .expect("shape matches data")
}

fn snr_db(reference: &Array4<f32>, output: &Array4<f32>) -> f64 {
    let signal: f64 = reference.iter().map(|v| f64::from(*v).powi(2)).sum();
    let noise: f64 = reference
        .iter()
        .zip(output)
        .map(|(r, o)| f64::from(r - o).powi(2))
        .sum();
    10.0 * (signal / noise).log10()
}

fn check_real_model_on_cuda(model: &str, min_snr_db: f64) {
    let model_path = repo_path(&format!("scratch/models/{model}"));
    let input_path = repo_path("scratch/ref/chunks/spec/chunk0_spec_in.npy");
    let reference_path = repo_path("scratch/ref/chunks/spec/chunk0_spec_out.npy");
    if let Some(missing) = [&model_path, &input_path, &reference_path]
        .into_iter()
        .find(|p| !p.is_file())
    {
        println!("skipped: {} not present", missing.display());
        return;
    }
    init_managed_cuda();
    let input = read_npy(input_path);
    let reference = read_npy(reference_path);
    let mut engine =
        Engine::load(model_path, Device::Cuda, &Options::default()).expect("load on CUDA");
    assert_eq!(engine.active_device(), Device::Cuda, "silent CPU fallback");
    let output = engine.run(input.view()).expect("run on CUDA");
    assert_eq!(output.dim(), input.dim());
    let snr = snr_db(&reference, &output);
    println!("{model}: chunk 0 SNR vs PyTorch {snr:.1} dB");
    assert!(
        snr >= min_snr_db,
        "{model}: SNR {snr:.1} dB below {min_snr_db} dB"
    );
}

#[test]
#[ignore = "needs the real model and the GPU; run through scripts/gpu.sh"]
fn real_fp32_model_runs_on_managed_cuda() {
    check_real_model_on_cuda("mel-roformer-vocals.fp32.onnx", 60.0);
}

#[test]
#[ignore = "needs the real model and the GPU; run through scripts/gpu.sh"]
fn real_fp16_model_runs_on_managed_cuda() {
    check_real_model_on_cuda("mel-roformer-vocals.fp16.onnx", 30.0);
}
