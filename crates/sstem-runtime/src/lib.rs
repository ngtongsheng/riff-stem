//! Model cache, verified downloads and managed tools. Sits above the engine, below core.

mod archive;
mod cache;
mod convert;
pub mod cuda;
mod disk;
mod download;
mod error;
mod event;
mod ffmpeg;
pub mod gpu;
mod load;
mod lock;
pub mod models;
pub mod ort_lib;
mod plan;
mod process;
mod registry;
mod source;
#[cfg(feature = "managed-tools")]
mod tools;
mod uv;
mod vr_layout;

pub use cache::Cache;
pub use disk::{CachePart, CacheSizes, Cleared, Sweep, bytes_under};
pub use download::download;
pub use error::{Error, ErrorKind, Result};
pub use event::Event;
pub use ffmpeg::{Ffmpeg, ffmpeg, find_ffmpeg, on_path};
pub use load::{Fallback, Host, Loaded, Probe, load, probe};
pub use lock::DeviceLock;
pub use plan::{DeviceRequest, default_precision};
pub use process::hidden_command;
pub use registry::{
    ChunkParams, MdxChunk, ModelEntry, ModelFile, Precision, Quality, Registry, RoformerChunk,
    Status, UnsupportedModel,
};
pub use source::{SourceMeta, YtDlp};
pub use sstem_engine::{CudaDirs, Device, Engine, Error as EngineError, Options};
pub use vr_layout::{ConvertChannels, VrBand, VrChunk, VrLayout};
