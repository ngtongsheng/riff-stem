use std::path::PathBuf;

use thiserror::Error;

use crate::Device;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Coarse class the CLI maps to an exit code (D13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Download,
    DeviceForced,
    Source,
    Input,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("download of {what} failed: {reason}")]
    Download { what: String, reason: String },
    #[error("cannot access {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("no cache directory: set RIFF_STEM_CACHE or the platform's home/cache variable")]
    NoCacheRoot,
    #[error("unknown model or preset `{0}`")]
    UnknownModel(String),
    #[error("model {id} ({arch}) is not supported yet")]
    UnsupportedModel { id: String, arch: String },
    #[error("model `{id}` has no {precision} file")]
    NoPrecision { id: String, precision: String },
    #[error("invalid model registry: {0}")]
    Manifest(String),
    #[error("cannot unpack {what}: {reason}")]
    Extract { what: String, reason: String },
    #[error("cannot convert {what} to ONNX: {reason}")]
    Convert { what: String, reason: String },
    #[error("no {what} for this platform")]
    Unsupported { what: String },
    #[error("cannot read the source: {reason}")]
    Source { reason: String },
    #[error("{device} is not usable: {reason}")]
    DeviceUnavailable { device: Device, reason: String },
    #[error("cannot load the model on {device}: {source}")]
    Engine {
        device: Device,
        #[source]
        source: riff_stem_engine::Error,
    },
    #[error("{device} was requested and cannot be used: {reason}")]
    DeviceForced { device: Device, reason: String },
}

impl Error {
    pub fn kind(&self) -> ErrorKind {
        match self {
            // Cache files only change while a download is fetched, unpacked or converted; a failure there is a
            // download failure.
            Self::Download { .. }
            | Self::Io { .. }
            | Self::Extract { .. }
            | Self::Convert { .. } => ErrorKind::Download,
            Self::Source { .. } => ErrorKind::Source,
            Self::DeviceForced { .. } => ErrorKind::DeviceForced,
            Self::NoCacheRoot
            | Self::UnknownModel(_)
            | Self::UnsupportedModel { .. }
            | Self::NoPrecision { .. }
            | Self::Manifest(_)
            | Self::Unsupported { .. }
            | Self::DeviceUnavailable { .. }
            | Self::Engine { .. } => ErrorKind::Input,
        }
    }

    pub(crate) fn io(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}
