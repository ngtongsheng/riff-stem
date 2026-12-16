//! Separation library for riff-stem. Audio I/O first; the pipeline joins it later.

pub mod audio;
mod error;

pub use error::{Error, ErrorKind, Result};
