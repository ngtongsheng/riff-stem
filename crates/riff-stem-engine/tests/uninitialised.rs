//! Own test binary: every other test loads ONNX Runtime, and that is process-wide.

use std::path::PathBuf;

use riff_stem_engine::{Device, Engine, Error, Options};

#[test]
fn loading_before_init_is_a_clear_error() {
    let model = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/onnx/tiny.onnx");
    let result = Engine::load(model, Device::Cpu, &Options::default());
    assert!(matches!(result, Err(Error::NotInitialised)));
}
