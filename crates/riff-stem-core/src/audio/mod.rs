//! Audio model inside core (D3): planar stereo f32 at 44.1 kHz.

mod decode;
mod ffmpeg;
mod resample;
mod write;

use std::path::Path;

use crate::Result;

pub use write::{Format, write};

/// Sample rate of every buffer in core. Models and the references work at 44.1 kHz.
pub const SAMPLE_RATE: u32 = 44_100;

/// Planar stereo audio at [`SAMPLE_RATE`].
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub channels: [Vec<f32>; 2],
}

impl Pcm {
    pub fn frames(&self) -> usize {
        self.channels[0].len()
    }

    /// Cuts down to the middle `frames`; audio no longer than that stays whole.
    pub fn keep_middle(&mut self, frames: usize) {
        let start = self.frames().saturating_sub(frames) / 2;
        for channel in &mut self.channels {
            channel.truncate(start + frames);
            channel.drain(..start);
        }
    }
}

/// Stereo audio at `rate` brought to [`SAMPLE_RATE`].
pub(crate) fn at_core_rate(channels: [Vec<f32>; 2], rate: u32) -> Result<Pcm> {
    resample::to_core_rate(decode::Raw { rate, channels })
}

/// Decodes a file to [`Pcm`]. Falls back to ffmpeg on PATH when symphonia cannot read the format.
pub fn load_path(path: &Path) -> Result<Pcm> {
    let raw = match decode::decode_path(path)? {
        decode::Decoded::Pcm(raw) => raw,
        decode::Decoded::Unsupported(reason) => {
            return ffmpeg::decode_path(path, &decode::describe_path(path), &reason);
        }
    };
    resample::to_core_rate(raw)
}

/// Decodes an in-memory file (D4) to [`Pcm`]. Same ffmpeg fallback as [`load_path`], fed the same bytes.
pub fn load_bytes(bytes: &[u8]) -> Result<Pcm> {
    let shared: std::sync::Arc<[u8]> = bytes.into();
    let raw = match decode::decode_bytes(shared)? {
        decode::Decoded::Pcm(raw) => raw,
        decode::Decoded::Unsupported(reason) => {
            return ffmpeg::decode_bytes(bytes, &reason);
        }
    };
    resample::to_core_rate(raw)
}
