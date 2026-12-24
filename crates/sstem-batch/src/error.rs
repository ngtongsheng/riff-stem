use thiserror::Error;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// A missing or unreadable input or settings file, an unknown model or stem.
    Input,
    Download,
    /// The requested device cannot be used; `auto` would have fallen back.
    DeviceForced,
    OutOfMemory,
    /// yt-dlp could not read the URL.
    Source,
    /// An output or settings file could not be written.
    Output,
    Cancelled,
}

/// Cloneable, so a failed model load can fail every later input the same way.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl From<sstem_core::Error> for Error {
    fn from(error: sstem_core::Error) -> Self {
        use sstem_core::ErrorKind as K;
        let kind = match error.kind() {
            K::Input => ErrorKind::Input,
            K::Download => ErrorKind::Download,
            K::DeviceForced => ErrorKind::DeviceForced,
            K::Source => ErrorKind::Source,
            K::OutOfMemory => ErrorKind::OutOfMemory,
            K::Cancelled => ErrorKind::Cancelled,
            K::Output => ErrorKind::Output,
        };
        Self::new(kind, error.to_string())
    }
}

impl From<sstem_runtime::Error> for Error {
    fn from(error: sstem_runtime::Error) -> Self {
        sstem_core::Error::from(error).into()
    }
}
