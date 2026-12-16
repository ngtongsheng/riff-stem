//! ONNX Runtime sessions and execution-provider choice. The only crate that names `ort`.

mod device;
mod error;
mod library;
mod session;

pub use device::Device;
pub use error::{Error, Result};
pub use library::{CudaDirs, init};
pub use session::{Engine, Options};
