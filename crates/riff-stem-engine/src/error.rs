use std::path::PathBuf;

use thiserror::Error;

use crate::Device;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("ONNX Runtime is not loaded: call riff_stem_engine::init first")]
    NotInitialised,
    #[error(
        "ONNX Runtime is already loaded from {}, cannot load {}", loaded.display(), requested.display()
    )]
    AlreadyInitialised { loaded: PathBuf, requested: PathBuf },
    #[error("cannot load ONNX Runtime from {}: {source}", path.display())]
    LoadLibrary {
        path: PathBuf,
        #[source]
        source: ort::LoadDynamicError,
    },
    #[error("cannot load the CUDA libraries: {source}")]
    CudaLibraries {
        #[source]
        source: ort::Error,
    },
    #[error("{device} is not supported on this operating system")]
    Unsupported { device: Device },
    #[error("{device} execution provider is not in this ONNX Runtime build")]
    ProviderUnavailable { device: Device },
    #[error(
        "{device} execution provider failed to register (missing libraries or driver?): {source}"
    )]
    ProviderRegistration {
        device: Device,
        #[source]
        source: ort::Error,
    },
    #[error("ONNX Runtime failed while {context}: {source}")]
    Ort {
        context: &'static str,
        #[source]
        source: ort::Error,
    },
    #[error(
        "model must have one input and one output, found {inputs} inputs and {outputs} outputs"
    )]
    ModelContract { inputs: usize, outputs: usize },
    #[error("model output has {got} dimensions, expected 4")]
    OutputRank { got: usize },
}
