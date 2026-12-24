//! Audio model inside core (D3): planar stereo f32 at 44.1 kHz.

mod decode;
mod ffmpeg;
mod resample;
mod write;

use std::path::{Path, PathBuf};

use sstem_runtime::{Cache, Event};

use crate::Result;

pub use write::{Format, prepare_write, write, write_with};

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

/// Decodes a file to [`Pcm`]. Falls back to ffmpeg on PATH when symphonia cannot read the format; downloads
/// nothing.
pub fn load_path(path: &Path) -> Result<Pcm> {
    decode_file(path, || Ok(sstem_runtime::on_path("ffmpeg")))
}

/// [`load_path`] that may fetch ffmpeg into `cache` (`None`: `Cache::from_env()`) when PATH has none.
pub fn load_path_with(
    path: &Path,
    cache: Option<&Cache>,
    events: &mut dyn FnMut(Event),
) -> Result<Pcm> {
    decode_file(path, || fetched(cache, events))
}

/// Decodes an in-memory file (D4) to [`Pcm`]. Same ffmpeg fallback as [`load_path`], fed the same bytes.
pub fn load_bytes(bytes: &[u8]) -> Result<Pcm> {
    decode_memory(bytes, || Ok(sstem_runtime::on_path("ffmpeg")))
}

/// [`load_bytes`] with the ffmpeg of [`load_path_with`].
pub fn load_bytes_with(
    bytes: &[u8],
    cache: Option<&Cache>,
    events: &mut dyn FnMut(Event),
) -> Result<Pcm> {
    decode_memory(bytes, || fetched(cache, events))
}

fn fetched(cache: Option<&Cache>, events: &mut dyn FnMut(Event)) -> Result<Option<PathBuf>> {
    let cache = match cache {
        Some(cache) => cache.clone(),
        None => Cache::from_env()?,
    };
    Ok(sstem_runtime::ffmpeg(&cache, events)?)
}

/// `ffmpeg` is only asked for when symphonia cannot read the format.
fn decode_file(path: &Path, ffmpeg: impl FnOnce() -> Result<Option<PathBuf>>) -> Result<Pcm> {
    let raw = match decode::decode_path(path)? {
        decode::Decoded::Pcm(raw) => raw,
        decode::Decoded::Unsupported(reason) => {
            let what = decode::describe_path(path);
            let program = ffmpeg()?.ok_or_else(|| ffmpeg::missing(&what, &reason))?;
            return ffmpeg::decode_path(&program, path, &what, &reason);
        }
    };
    resample::to_core_rate(raw)
}

fn decode_memory(bytes: &[u8], ffmpeg: impl FnOnce() -> Result<Option<PathBuf>>) -> Result<Pcm> {
    let shared: std::sync::Arc<[u8]> = bytes.into();
    let raw = match decode::decode_bytes(shared)? {
        decode::Decoded::Pcm(raw) => raw,
        decode::Decoded::Unsupported(reason) => {
            let program = ffmpeg()?.ok_or_else(|| ffmpeg::missing("the input", &reason))?;
            return ffmpeg::decode_bytes(&program, bytes, &reason);
        }
    };
    resample::to_core_rate(raw)
}
