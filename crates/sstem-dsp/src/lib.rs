//! STFT/iSTFT, windows, chunking and overlap-add. Pure Rust, no I/O.

mod chunk;
mod error;
mod mdx;
mod stft;
pub mod vr;

pub use chunk::{
    Analyser, CHANNELS, ChunkPlan, ChunkScheme, Chunker, Roformer, SpecChunk, Synthesiser,
    chunk_starts, hamming_symmetric,
};
pub use error::{Error, Result};
pub use mdx::{MDX_PLANES, Mdx, hanning};
pub use stft::{Stft, hann_periodic};
