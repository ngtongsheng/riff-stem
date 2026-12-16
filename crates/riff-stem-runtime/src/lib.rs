//! Model cache, verified downloads and managed tools. Sits above the engine, below core.

mod archive;
mod cache;
pub mod cuda;
mod download;
mod error;
mod event;
mod lock;
pub mod models;
pub mod ort_lib;
mod registry;
mod source;
#[cfg(feature = "managed-tools")]
mod tools;

pub use cache::Cache;
pub use download::download;
pub use error::{Error, ErrorKind, Result};
pub use event::Event;
pub use lock::DeviceLock;
pub use registry::{ChunkParams, ModelEntry, ModelFile, Precision, Registry, Status};
pub use riff_stem_engine::{CudaDirs, Device, Engine, Options};
pub use source::{SourceMeta, YtDlp};
