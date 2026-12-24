use std::path::PathBuf;

use sstem_runtime::EngineError;
use thiserror::Error;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Coarse class the CLI maps to an exit code (D11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Input,
    Download,
    DeviceForced,
    Source,
    OutOfMemory,
    Cancelled,
    Output,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Input(String),
    #[error("cannot write {}: {reason}", path.display())]
    Output { path: PathBuf, reason: String },
    #[error(transparent)]
    Runtime(#[from] sstem_runtime::Error),
    /// A batch of one chunk still ran out of memory (D8).
    #[error("out of memory even with one chunk per batch: {0}")]
    OutOfMemory(String),
    #[error("cancelled")]
    Cancelled,
    #[error("the model failed: {0}")]
    Model(#[source] EngineError),
    /// Chunk parameters the scheme rejects, or audio whose channels differ in length.
    #[error("cannot chunk the audio: {0}")]
    Dsp(#[from] sstem_dsp::Error),
}

impl Error {
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Input(_) | Self::Model(_) | Self::Dsp(_) => ErrorKind::Input,
            Self::Output { .. } => ErrorKind::Output,
            Self::OutOfMemory(_) => ErrorKind::OutOfMemory,
            Self::Cancelled => ErrorKind::Cancelled,
            Self::Runtime(error) => match error.kind() {
                sstem_runtime::ErrorKind::Input => ErrorKind::Input,
                sstem_runtime::ErrorKind::Download => ErrorKind::Download,
                sstem_runtime::ErrorKind::DeviceForced => ErrorKind::DeviceForced,
                sstem_runtime::ErrorKind::Source => ErrorKind::Source,
            },
        }
    }

    pub(crate) fn output(path: &std::path::Path, reason: impl ToString) -> Self {
        Self::Output {
            path: path.to_path_buf(),
            reason: reason.to_string(),
        }
    }
}
