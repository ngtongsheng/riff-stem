//! rubato sinc resampling to [`SAMPLE_RATE`].

use rubato::audioadapter_buffers::direct::SequentialSliceOfVecs;
use rubato::{
    Async, FixedAsync, Resampler, SincInterpolationParameters, SincInterpolationType,
    WindowFunction,
};

use super::decode::Raw;
use super::{Pcm, SAMPLE_RATE};
use crate::{Error, Result};

const CHUNK_FRAMES: usize = 1024;
const SINC_LEN: usize = 256;
/// The filter's group delay in input frames.
const HALF_FILTER: usize = SINC_LEN / 2;

pub(super) fn to_core_rate(raw: Raw) -> Result<Pcm> {
    if raw.rate == SAMPLE_RATE {
        return Ok(Pcm {
            channels: raw.channels,
        });
    }
    let params = SincInterpolationParameters::new(SINC_LEN, WindowFunction::BlackmanHarris2)
        .oversampling_factor(256)
        .interpolation(SincInterpolationType::Cubic);
    let ratio = f64::from(SAMPLE_RATE) / f64::from(raw.rate);
    let mut resampler =
        Async::<f32>::new_sinc(ratio, 1.0, &params, CHUNK_FRAMES, 2, FixedAsync::Input)
            .map_err(|e| Error::Input(format!("cannot resample from {} Hz: {e}", raw.rate)))?;

    // Output frame j of rubato holds the input at (j + 1) / ratio - HALF_FILTER, but process_all drops only
    // floor(HALF_FILTER * ratio) frames: the fractional rest is a phase error (about 25 dB SNR on a
    // 1 kHz tone). With the ratio reduced to a/b, leading zeros that make (lead + HALF_FILTER) a
    // multiple of b turn the whole delay into a whole number of output frames, dropped here.
    let g = gcd(raw.rate, SAMPLE_RATE) as usize;
    let (a, b) = (SAMPLE_RATE as usize / g, raw.rate as usize / g);
    let lead = b - HALF_FILTER % b;
    let drop_frames = (lead + HALF_FILTER) / b * a - 1 - HALF_FILTER * a / b;
    let wanted = (raw.channels[0].len() * a).div_ceil(b);
    let padded = raw
        .channels
        .iter()
        .map(|channel| {
            let mut padded = vec![0.0; lead];
            padded.extend_from_slice(channel);
            padded.resize(padded.len() + SINC_LEN, 0.0);
            padded
        })
        .collect::<Vec<_>>();
    let frames = padded[0].len();

    let input = SequentialSliceOfVecs::new(&padded, 2, frames).map_err(resample_error)?;
    let output = resampler
        .process_all(&input, frames, None)
        .map_err(resample_error)?;
    let interleaved = output.take_data();

    let mut channels = [Vec::with_capacity(wanted), Vec::with_capacity(wanted)];
    for frame in interleaved
        .as_chunks::<2>()
        .0
        .iter()
        .skip(drop_frames)
        .take(wanted)
    {
        channels[0].push(frame[0]);
        channels[1].push(frame[1]);
    }
    Ok(Pcm { channels })
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn resample_error(e: impl std::fmt::Display) -> Error {
    Error::Input(format!("cannot resample: {e}"))
}
