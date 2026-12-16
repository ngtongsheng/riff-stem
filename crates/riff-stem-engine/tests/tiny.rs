use std::path::{Path, PathBuf};

use ndarray::{Array4, Axis};
use riff_stem_engine::{Device, Engine, Error, Options, init};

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

/// The CPU tests load the base ONNX Runtime set that `scripts/check.sh` fetches and exports (D12).
fn ort_dylib() -> PathBuf {
    std::env::var_os("ORT_DYLIB_PATH")
        .map(PathBuf::from)
        .expect("ORT_DYLIB_PATH must name the ONNX Runtime library; run bash scripts/check.sh")
}

fn init_ort() {
    init(&ort_dylib(), None).expect("ONNX Runtime loads from ORT_DYLIB_PATH");
}

fn tiny_engine() -> Engine {
    init_ort();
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
fn init_is_idempotent_but_refuses_another_library() {
    init_ort();
    init_ort();
    let other = Path::new("elsewhere").join("onnxruntime.dll");
    assert!(matches!(
        init(&other, None),
        Err(Error::AlreadyInitialised { .. })
    ));
}

#[test]
fn missing_model_is_an_error() {
    init_ort();
    let result = Engine::load(
        repo_path("fixtures/onnx/missing.onnx"),
        Device::Cpu,
        &Options::default(),
    );
    assert!(matches!(result, Err(Error::Ort { .. })));
}

#[test]
fn provider_of_another_platform_is_rejected_not_replaced() {
    init_ort();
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
