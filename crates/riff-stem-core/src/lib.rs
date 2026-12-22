//! Separation library for riff-stem: decode, separate with a Roformer, MDX-Net or VR Architecture
//! model, write stems.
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
mod vr;

pub use cancel::CancellationToken;
pub use error::{Error, ErrorKind, Result};
pub use pipeline::Network;
pub use riff_stem_dsp::SpecChunk;
pub use riff_stem_runtime::{
    Cache, ChunkParams, ConvertChannels, Device, DeviceRequest, EngineError, Event, Host, MdxChunk,
    Precision, RoformerChunk, VrBand, VrChunk, VrLayout,
};
pub use separator::{
    Options, Separator, Stem, StemAudio, Stems, check_overlap, separate, separate_pcm,
};
pub use vr::{DEFAULT_AGGRESSION, DEFAULT_WINDOW, check_aggression, check_window};
