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
    /// The device or host ran out of memory (D8). Core splits the batch and retries.
    #[error("out of memory: {message}")]
    OutOfMemory { message: String },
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

/// Whether an ONNX Runtime failure message is an allocation failure, case-insensitively. Matches the CUDA arena
/// text a real oversized batch produced ("Available memory of N is smaller than requested bytes of M", L2 #07),
/// the older "Failed to allocate memory", the driver's "out of memory" and the CPU allocator's `bad_alloc`.
pub(crate) fn is_out_of_memory(message: &str) -> bool {
    let message = message.to_ascii_lowercase();
    [
        "is smaller than requested bytes",
        "failed to allocate memory",
        "out of memory",
        "bad_alloc",
    ]
    .iter()
    .any(|needle| message.contains(needle))
}

/// An ONNX Runtime failure while `context`: out of memory when the message says so, else `Ort`.
pub(crate) fn classify(context: &'static str, source: ort::Error) -> Error {
    if is_out_of_memory(source.message()) {
        Error::OutOfMemory {
            message: source.message().to_owned(),
        }
    } else {
        Error::Ort { context, source }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocation_failures_are_out_of_memory() {
        for message in [
            // The real CUDA failure for 4 fp32 Mel-Roformer chunks on a 16 GB card.
            "Non-zero status code returned while running MatMul node. Name:'/layers.0.0/layers.0.0/attend/MatMul' \
             Status Message: bfc_arena.cc:360 onnxruntime::BFCArena::AllocateRawInternal Available memory of \
             8434543872 is smaller than requested bytes of 9309703680",
            "Failed to allocate memory for requested buffer of size 1073741824",
            "CUDA failure 2: out of memory ; GPU=0",
            "BFCArena: Out Of Memory while trying to allocate",
            "std::bad_alloc",
        ] {
            assert!(is_out_of_memory(message), "{message}");
        }
    }

    #[test]
    fn other_failures_are_not() {
        for message in [
            "Invalid input shape",
            "CUDA failure 700: an illegal memory access was encountered",
            "",
        ] {
            assert!(!is_out_of_memory(message), "{message}");
        }
    }
}
