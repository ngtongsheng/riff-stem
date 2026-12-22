//! Separation library for riff-stem: decode, separate with the Roformer or MDX-Net chunk scheme, write stems.
//!
//! Load once with [`Separator::load`] and call [`Separator::separate_file`] or [`Separator::separate_pcm`] per
//! input, or use the one-shot [`separate`].

pub mod audio;
mod cancel;
mod denoise;
mod error;
mod pipeline;
mod scheme;
mod separator;

pub use cancel::CancellationToken;
pub use error::{Error, ErrorKind, Result};
pub use pipeline::Network;
pub use riff_stem_dsp::SpecChunk;
pub use riff_stem_runtime::{
    Cache, ChunkParams, Device, DeviceRequest, EngineError, Event, Host, MdxChunk, Precision,
    RoformerChunk,
};
pub use separator::{
    Options, Separator, Stem, StemAudio, Stems, check_overlap, separate, separate_pcm,
};
