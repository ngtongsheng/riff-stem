//! STFT/iSTFT, windows, chunking and overlap-add. Pure Rust, no I/O.

mod chunk;
mod error;
mod stft;

pub use chunk::{CHANNELS, Chunker, SpecChunk, chunk_starts, hamming_symmetric};
pub use error::{Error, Result};
pub use stft::{Stft, hann_periodic};
