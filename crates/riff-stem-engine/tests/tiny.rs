use std::{fs, path::PathBuf};

use ndarray::{Array4, Axis};
use riff_stem_engine::{Device, Engine, Error, Options};

const TINY_SHAPE: (usize, usize, usize, usize) = (3, 258, 129, 2);

fn repo_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Deterministic non-trivial spectrogram, different per batch item.
fn test_batch(shape: (usize, usize, usize, usize)) -> Array4<f32> {
    Array4::from_shape_fn(shape, |(b, f, t, c)| {
        let phase = 0.37 * f as f32 + 0.11 * t as f32 + 1.7 * c as f32 + 0.9 * b as f32;
        phase.sin() + 0.25 * (0.05 * (f * t) as f32).cos()
    })
}

fn tiny_engine() -> Engine {
    Engine::load(
        repo_path("fixtures/onnx/tiny.onnx"),
        Device::Cpu,
        &Options::default(),
    )
    .expect("tiny model loads on CPU")
}

#[test]
fn tiny_model_runs_on_cpu() {
    let mut engine = tiny_engine();
    assert_eq!(engine.active_device(), Device::Cpu);
    let input = test_batch(TINY_SHAPE);
    let output = engine.run(input.view()).expect("run");
    assert_eq!(output.dim(), TINY_SHAPE);
    assert!(output.iter().all(|v| v.is_finite()));
    assert!(
        output.iter().zip(&input).any(|(o, i)| (o - i).abs() > 1e-3),
        "model changed nothing"
    );
}

#[test]
fn batch_items_are_independent() {
    let mut engine = tiny_engine();
    let input = test_batch(TINY_SHAPE);
    let together = engine.run(input.view()).expect("batch run");
    for b in 0..TINY_SHAPE.0 {
        let single = input.index_axis(Axis(0), b).insert_axis(Axis(0));
        let alone = engine.run(single).expect("single run");
        let diff =
            (&alone.index_axis(Axis(0), 0) - &together.index_axis(Axis(0), b)).mapv(f32::abs);
        assert!(
            diff.iter().all(|d| *d < 1e-5),
            "item {b} differs when batched"
        );
    }
}

#[test]
fn non_contiguous_input_matches_contiguous() {
    let mut engine = tiny_engine();
    let input = test_batch(TINY_SHAPE);
    let expected = engine.run(input.view()).expect("contiguous run");
    // Same values behind a transposed copy: a permuted-stride layout the engine must normalise.
    let mut stored = Array4::<f32>::zeros((TINY_SHAPE.0, TINY_SHAPE.2, TINY_SHAPE.1, TINY_SHAPE.3));
    stored.assign(&input.view().permuted_axes([0, 2, 1, 3]));
    let view = stored.view().permuted_axes([0, 2, 1, 3]);
    assert!(!view.is_standard_layout());
    let actual = engine.run(view).expect("strided run");
    assert_eq!(actual, expected);
}

#[test]
fn wrong_shape_is_an_error() {
    let mut engine = tiny_engine();
    let input = Array4::<f32>::zeros((1, 10, 10, 2));
    assert!(matches!(engine.run(input.view()), Err(Error::Ort { .. })));
}

#[test]
fn missing_model_is_an_error() {
    let result = Engine::load(
        repo_path("fixtures/onnx/missing.onnx"),
        Device::Cpu,
        &Options::default(),
    );
    assert!(matches!(result, Err(Error::Ort { .. })));
}

#[test]
fn provider_of_another_platform_is_rejected_not_replaced() {
    let foreign = if cfg!(target_os = "macos") {
        Device::DirectMl
    } else {
        Device::CoreMl
    };
    let result = Engine::load(
        repo_path("fixtures/onnx/tiny.onnx"),
        foreign,
        &Options::default(),
    );
    assert!(matches!(result, Err(Error::Unsupported { device }) if device == foreign));
}

// ---- real model, local only (needs scratch/models, scratch/ref, the GPU and scratch/cuda-libs) ----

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

/// Cargo's build-dir layout puts test executables outside `target/<profile>`, where `ort`'s `copy-dylibs`
/// leaves the provider libraries, and ONNX Runtime looks for them next to the executable.
fn place_provider_libraries_beside_test_exe() {
    let exe = std::env::current_exe().expect("test exe path");
    let exe_dir = exe.parent().expect("exe dir");
    let Some(source_dir) = exe_dir.ancestors().skip(1).find(|dir| {
        fs::read_dir(dir).is_ok_and(|mut entries| {
            entries.any(|e| e.is_ok_and(|e| is_provider_library(&e.file_name().to_string_lossy())))
        })
    }) else {
        return;
    };
    for entry in fs::read_dir(source_dir).expect("read target dir").flatten() {
        let name = entry.file_name();
        let target = exe_dir.join(&name);
        if is_provider_library(&name.to_string_lossy()) && !target.exists() {
            fs::copy(entry.path(), target).expect("copy provider library");
        }
    }
}

fn is_provider_library(name: &str) -> bool {
    name.contains("onnxruntime_providers") || name.eq_ignore_ascii_case("DirectML.dll")
}

fn check_real_model_on_cuda(model: &str, min_snr_db: f64) {
    place_provider_libraries_beside_test_exe();
    let model_path = repo_path(&format!("scratch/models/{model}"));
    let input = read_npy(repo_path("scratch/ref/chunks/spec/chunk0_spec_in.npy"));
    let reference = read_npy(repo_path("scratch/ref/chunks/spec/chunk0_spec_out.npy"));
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
#[ignore = "needs the real model, the GPU and CUDA libs; run through scripts/gpu.sh"]
fn real_fp32_model_runs_on_cuda() {
    check_real_model_on_cuda("mel-roformer-vocals.fp32.onnx", 60.0);
}

#[test]
#[ignore = "needs the real model, the GPU and CUDA libs; run through scripts/gpu.sh"]
fn real_fp16_model_runs_on_cuda() {
    check_real_model_on_cuda("mel-roformer-vocals.fp16.onnx", 30.0);
}

#[cfg(windows)]
#[test]
#[ignore = "needs a DirectX 12 GPU; run through scripts/gpu.sh"]
fn tiny_model_on_direct_ml_matches_cpu() {
    place_provider_libraries_beside_test_exe();
    let input = test_batch(TINY_SHAPE);
    let expected = tiny_engine().run(input.view()).expect("CPU run");
    let mut engine = Engine::load(
        repo_path("fixtures/onnx/tiny.onnx"),
        Device::DirectMl,
        &Options::default(),
    )
    .expect("load on DirectML");
    assert_eq!(engine.active_device(), Device::DirectMl);
    let actual = engine.run(input.view()).expect("DirectML run");
    let worst = (&actual - &expected)
        .mapv(f32::abs)
        .fold(0.0_f32, |a, b| a.max(*b));
    assert!(worst < 1e-3, "DirectML differs from CPU by {worst}");
}
