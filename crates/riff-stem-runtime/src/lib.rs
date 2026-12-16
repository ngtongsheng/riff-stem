//! Model cache, verified downloads and managed tools. Sits above the engine, below core.

mod cache;
mod download;
mod error;
mod event;
pub mod models;
mod registry;

pub use cache::Cache;
pub use download::download;
pub use error::{Error, ErrorKind, Result};
pub use event::Event;
pub use registry::{ChunkParams, ModelEntry, ModelFile, Precision, Registry, Status};
