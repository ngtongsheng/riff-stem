//! `Host::load` and `Host::probe` against a temp cache: the tiny model is planted in the cache, the base ONNX Runtime
//! set is copied from `ORT_DYLIB_PATH` (D12), so nothing touches the network or the GPU. The CUDA end-to-end test
//! is ignored; run it through `bash scripts/gpu.sh cargo test -p riff-stem-runtime -- --ignored`.

use std::fs;
use std::path::PathBuf;
// Only the driver-fallback tests take a device lock or plant ONNX Runtime; on macOS `auto` has no CUDA to fall from.
#[cfg(any(windows, target_os = "linux"))]
use std::{
    fs::{OpenOptions, TryLockError},
    path::Path,
};

use ndarray::Array4;
use riff_stem_runtime::gpu::{CudaVersion, Gpu, Nvidia};
use riff_stem_runtime::ort_lib::{self, OrtSet};
use riff_stem_runtime::{
    Cache, Device, DeviceRequest, ErrorKind, Event, Host, Precision, Registry, cuda,
};
use sha2::{Digest, Sha256};

const TINY_SHAPE: (usize, usize, usize, usize) = (3, 258, 129, 2);
const FP16_VRAM_PER_CHUNK_MIB: u32 = 6435;

fn tiny_model() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/onnx/tiny.onnx")
}

/// A registry whose only model is `tiny` with one file at `precision`; the URL is never fetched because the file is
/// planted with the right size and hash.
fn tiny_registry(precision: Precision, vram_per_chunk_mib: u32) -> Registry {
    let bytes = fs::read(tiny_model()).unwrap();
    let sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Registry::parse(&format!(
        r#"
[[model]]
id = "tiny"
preset = "tiny"
arch = "mel-band-roformer"
stems = ["a", "b"]
licence = "MIT"
source = "fixtures/onnx/tiny.onnx"
status = "runtime-tested"

[model.chunk]
n_fft = 256
hop = 64
dim_t = 129
num_overlap = 1

[model.files.{precision}]
file = "tiny.{precision}.onnx"
url = "http://127.0.0.1:9/tiny.onnx"
size = {size}
sha256 = "{sha256}"
vram_per_chunk_mib = {vram_per_chunk_mib}
"#,
        size = bytes.len(),
    ))
    .unwrap()
}

fn plant_model(cache: &Cache, precision: Precision) {
    let dir = cache.models().join("tiny");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(tiny_model(), dir.join(format!("tiny.{precision}.onnx"))).unwrap();
}

#[cfg(any(windows, target_os = "linux"))]
/// Copies the base ONNX Runtime set `scripts/check.sh` fetched into `cache`. `false` (with a note) without it.
fn plant_base_ort(cache: &Cache) -> bool {
    let Some(dylib) = std::env::var_os("ORT_DYLIB_PATH").map(PathBuf::from) else {
        println!("skipped: ORT_DYLIB_PATH not set; run bash scripts/check.sh");
        return false;
    };
    let target = ort_lib::dir(cache, OrtSet::Base);
    fs::create_dir_all(&target).unwrap();
    for entry in fs::read_dir(dylib.parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            fs::copy(&path, target.join(path.file_name().unwrap())).unwrap();
        }
    }
    true
}

/// Marks the CUDA ONNX Runtime set and CUDA libraries as installed while leaving them empty, so loading them fails
/// without any download: the injected failing step.
fn break_cuda(cache: &Cache) {
    fs::create_dir_all(ort_lib::dir(cache, OrtSet::Cuda)).unwrap();
    fs::create_dir_all(cuda::dir(cache)).unwrap();
}

fn host_with_cuda(registry: Registry) -> Host {
    Host {
        registry,
        gpu: Ok(Nvidia {
            driver: "621.40".to_owned(),
            cuda_version: CudaVersion {
                major: 13,
                minor: 5,
            },
            gpus: vec![Gpu {
                name: "Test GPU".to_owned(),
                memory_total_mib: 16311,
                memory_free_mib: 15900,
            }],
        }),
    }
}

fn host_without_gpu(registry: Registry) -> Host {
    Host {
        registry,
        gpu: Err("nvidia-smi not found: no NVIDIA driver installed".to_owned()),
    }
}

fn test_batch() -> Array4<f32> {
    Array4::from_shape_fn(TINY_SHAPE, |(b, f, t, c)| {
        (0.37 * f as f32 + 0.11 * t as f32 + 1.7 * c as f32 + 0.9 * b as f32).sin()
    })
}

#[cfg(any(windows, target_os = "linux"))]
fn is_locked(path: &Path) -> bool {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    matches!(file.try_lock(), Err(TryLockError::WouldBlock))
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn broken_cuda_falls_back_to_cpu_with_the_reason() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path());
    if !plant_base_ort(&cache) {
        return;
    }
    plant_model(&cache, Precision::Fp32);
    break_cuda(&cache);
    let host = host_with_cuda(tiny_registry(Precision::Fp32, 100));

    let mut events = Vec::new();
    let mut loaded = host
        .load(&cache, "tiny", None, DeviceRequest::Auto, None, &mut |e| {
            events.push(e)
        })
        .expect("falls back to the CPU");

    let fallbacks: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Fallback { from, to, reason } => Some((from, to, reason)),
            _ => None,
        })
        .collect();
    assert_eq!(fallbacks.len(), 1, "{events:?}");
    let (from, to, reason) = fallbacks[0];
    assert_eq!((from.as_str(), to.as_str()), ("CUDA", "CPU"));
    assert!(!reason.is_empty());
    assert_eq!(loaded.fallbacks.len(), 1);
    assert_eq!(loaded.fallbacks[0].reason, *reason);

    assert_eq!(loaded.device, Device::Cpu);
    assert_eq!(loaded.engine.active_device(), Device::Cpu);
    assert_eq!(loaded.precision, Precision::Fp32, "CPU default is fp32");
    assert_eq!(loaded.batch, 1);
    let output = loaded.engine.run(test_batch().view()).unwrap();
    assert_eq!(output.dim(), TINY_SHAPE);

    let lock = cache.locks().join("cpu.lock");
    assert!(is_locked(&lock), "the device lock stays with Loaded");
    drop(loaded);
    assert!(!is_locked(&lock), "dropping Loaded releases the lock");
}

#[test]
fn forced_cuda_that_fails_is_device_forced() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path());
    plant_model(&cache, Precision::Fp32);
    break_cuda(&cache);
    let host = host_with_cuda(tiny_registry(Precision::Fp32, 100));

    let mut events = Vec::new();
    let result = host.load(
        &cache,
        "tiny",
        None,
        DeviceRequest::Forced(Device::Cuda),
        None,
        &mut |e| events.push(e),
    );
    let error = result.err().expect("forced CUDA must not fall back");
    assert_eq!(error.kind(), ErrorKind::DeviceForced, "{error}");
    assert!(error.to_string().contains("CUDA"), "{error}");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Fallback { .. })),
        "{events:?}"
    );
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn no_driver_falls_back_without_fetching_cuda() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path());
    if !plant_base_ort(&cache) {
        return;
    }
    plant_model(&cache, Precision::Fp32);
    let host = host_without_gpu(tiny_registry(Precision::Fp32, 100));

    let mut events = Vec::new();
    let loaded = host
        .load(&cache, "tiny", None, DeviceRequest::Auto, None, &mut |e| {
            events.push(e)
        })
        .expect("CPU loads");
    assert_eq!(loaded.device, Device::Cpu);
    assert!(loaded.fallbacks[0].reason.contains("nvidia-smi"));
    assert!(
        !events.iter().any(|e| matches!(e, Event::Download { .. })),
        "{events:?}"
    );
    assert!(!ort_lib::dir(&cache, OrtSet::Cuda).exists());
}

#[test]
fn explicit_precision_the_model_lacks_is_input() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path());
    let host = host_without_gpu(tiny_registry(Precision::Fp32, 100));
    let result = host.load(
        &cache,
        "tiny",
        Some(Precision::Fp16),
        DeviceRequest::Auto,
        None,
        &mut |_| {},
    );
    assert_eq!(result.err().map(|e| e.kind()), Some(ErrorKind::Input));
}

#[test]
fn unknown_model_is_input() {
    let temp = tempfile::tempdir().unwrap();
    let host = host_without_gpu(tiny_registry(Precision::Fp32, 100));
    let result = host.load(
        &Cache::new(temp.path()),
        "nope",
        None,
        DeviceRequest::Auto,
        None,
        &mut |_| {},
    );
    assert_eq!(result.err().map(|e| e.kind()), Some(ErrorKind::Input));
}

#[test]
fn probe_without_a_driver_picks_the_cpu_path() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path());
    let probe = host_without_gpu(Registry::embedded().unwrap()).probe(&cache);
    // macOS needs no driver for its GPU: `auto` is CoreML there, which takes fp16 (P7).
    let (auto, model) = if cfg!(target_os = "macos") {
        (Device::CoreMl, "mel-roformer-vocals fp16")
    } else {
        (Device::Cpu, "mel-roformer-vocals fp32")
    };
    assert_eq!(probe.auto, auto);
    assert!(probe.gpu.is_err());
    let names: Vec<&str> = probe.downloads.iter().map(|(w, _)| w.as_str()).collect();
    assert!(names.contains(&model), "{names:?}");
    assert!(
        !names.iter().any(|n| n.contains("nvidia")),
        "no CUDA libraries without a driver: {names:?}"
    );
}

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn probe_with_cuda_counts_the_cuda_set_and_the_fp16_model() {
    let temp = tempfile::tempdir().unwrap();
    let cache = Cache::new(temp.path());
    let probe = host_with_cuda(Registry::embedded().unwrap()).probe(&cache);
    assert_eq!(probe.auto, Device::Cuda);
    let total: u64 = probe.downloads.iter().map(|(_, bytes)| bytes).sum();
    assert!(total > 1_000_000_000, "CUDA set plus model, got {total}");
    assert!(
        probe
            .downloads
            .iter()
            .any(|(w, _)| w == "mel-roformer-vocals fp16")
    );

    break_cuda(&cache);
    let installed = host_with_cuda(Registry::embedded().unwrap()).probe(&cache);
    assert_eq!(installed.downloads.len(), 1, "{:?}", installed.downloads);
}

/// Real driver, real downloads. The cache is a fixed temp directory kept between runs: ONNX Runtime holds its
/// libraries open, and the CUDA set is 1.4 GB.
#[test]
#[ignore = "downloads ~1.4 GB once and needs an NVIDIA GPU; run through scripts/gpu.sh"]
fn auto_picks_cuda_and_batches_by_free_vram() {
    let cache = Cache::new(std::env::temp_dir().join("riff-stem-load-test"));
    let mut host = Host::detect().unwrap();
    let free = host
        .gpu
        .as_ref()
        .expect("nvidia-smi works")
        .cuda_gpu()
        .expect("driver supports CUDA 13.2+")
        .memory_free_mib;
    host.registry = tiny_registry(Precision::Fp16, FP16_VRAM_PER_CHUNK_MIB);
    plant_model(&cache, Precision::Fp16);

    let mut events = |event: Event| {
        if let Event::Download { what, done, total } = &event
            && done == total
        {
            eprintln!("fetched {what} ({total} bytes)");
        }
    };
    let mut loaded = host
        .load(&cache, "tiny", None, DeviceRequest::Auto, None, &mut events)
        .expect("loads");
    assert_eq!(loaded.device, Device::Cuda, "{:?}", loaded.fallbacks);
    assert!(loaded.fallbacks.is_empty());
    assert_eq!(loaded.precision, Precision::Fp16);
    let output = loaded.engine.run(test_batch().view()).unwrap();
    assert_eq!(output.dim(), TINY_SHAPE);

    println!("free VRAM {free} MiB, batch {}", loaded.batch);
    if free >= 1024 + 2 * u64::from(FP16_VRAM_PER_CHUNK_MIB) {
        assert!(loaded.batch > 1, "free {free} MiB, batch {}", loaded.batch);
    } else {
        println!("note: free VRAM below two fp16 chunks; is the model server stopped?");
    }
}
