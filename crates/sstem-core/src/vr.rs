//! The VR Architecture flow, mirroring `VRSeparator` in audio-separator 0.49.1: the song's combined spectrogram, a mask
//! from the network window by window, then both stems from the masked spectrogram.

use sstem_dsp::SpecChunk;
use sstem_dsp::vr::{Band, ChannelMix, Fade, Layout, Mask, Spectrogram, VrBands, WindowPlan};
use sstem_runtime::{ConvertChannels, EngineError, VrBand, VrChunk, VrLayout};

use crate::audio::{self, Pcm, SAMPLE_RATE};
use crate::pipeline::{ModelStage, halved};
use crate::scheme::normalise;
use crate::{Error, Options, Result};

const WINDOWS: [u32; 3] = [320, 512, 1024];
/// The window of a separation whose [`Options::window`] is `None`.
pub const DEFAULT_WINDOW: u32 = 320;
/// The aggression of a separation whose [`Options::aggression`] is `None`.
pub const DEFAULT_AGGRESSION: i32 = 5;
const POST_PROCESS_THRESHOLD: f32 = 0.2;

/// Primary stems that are not an accompaniment (`NON_ACCOM_STEMS`); they take the reversed aggression.
const NON_ACCOMPANIMENT: [&str; 11] = [
    "vocals",
    "other",
    "bass",
    "drums",
    "guitar",
    "piano",
    "synthesizer",
    "strings",
    "woodwinds",
    "brass",
    "wind inst",
];

/// The values of [`Options::window`].
pub fn check_window(window: u32) -> Result<()> {
    if WINDOWS.contains(&window) {
        Ok(())
    } else {
        Err(Error::Input(format!(
            "window must be 320, 512 or 1024, got {window}"
        )))
    }
}

/// The range of [`Options::aggression`].
pub fn check_aggression(aggression: i32) -> Result<()> {
    if (-100..=100).contains(&aggression) {
        Ok(())
    } else {
        Err(Error::Input(format!(
            "aggression must be between -100 and 100, got {aggression}"
        )))
    }
}

/// A VR model's band maths and the settings of one separation.
pub(crate) struct Vr {
    bands: VrBands,
    /// The model's sample rate.
    rate: u32,
    window: usize,
    /// Frames of context the network drops on each side of a window.
    offset: usize,
    /// One STFT window of the longest band, in input samples.
    min_len: usize,
    aggression: i32,
    accompaniment: bool,
    tta: bool,
    post_process: bool,
}

impl Vr {
    /// `primary` is the network's stem. `options` have passed their checks.
    pub(crate) fn new(chunk: &VrChunk, primary: &str, options: &Options) -> Result<Self> {
        let min_len = chunk
            .layout
            .bands
            .iter()
            .map(|band| {
                (u64::from(band.n_fft) * u64::from(SAMPLE_RATE)).div_ceil(u64::from(band.sr.max(1)))
            })
            .max()
            .unwrap_or(0);
        Ok(Self {
            bands: VrBands::new(layout(&chunk.layout, chunk.v5_1))?,
            rate: chunk.layout.sr,
            window: options.window.unwrap_or(DEFAULT_WINDOW) as usize,
            offset: if chunk.v5_1 { 64 } else { 128 },
            min_len: min_len as usize,
            aggression: options.aggression.unwrap_or(DEFAULT_AGGRESSION),
            accompaniment: !NON_ACCOMPANIMENT.contains(&primary),
            tta: options.tta,
            post_process: options.post_process,
        })
    }

    /// The network's stem and what it leaves, each as long as `input` and peak-normalised unless `no_normalize`.
    pub(crate) fn split(
        &self,
        input: &Pcm,
        no_normalize: bool,
        stage: ModelStage,
    ) -> Result<[Pcm; 2]> {
        let len = input.frames();
        let spec = self.spectrogram(input)?;
        let mask = self.mask(&spec, stage)?;
        // A long song's spectrograms take hundreds of megabytes each, so each one goes as soon as it is used.
        let mut first = self.stem(mask.primary(&spec)?, len)?;
        let rest = mask.secondary(&spec)?;
        drop((spec, mask));
        let mut second = self.stem(rest, len)?;
        // The input is never scaled here, so without this step the stems are at its level.
        if !no_normalize {
            normalise(&mut first);
            normalise(&mut second);
        }
        Ok([first, second])
    }

    fn spectrogram(&self, input: &Pcm) -> Result<Spectrogram> {
        if input.frames() >= self.min_len {
            return Ok(self.bands.split(&input.channels, SAMPLE_RATE)?);
        }
        let padded = input.channels.clone().map(|mut channel| {
            channel.resize(self.min_len, 0.0);
            channel
        });
        Ok(self.bands.split(&padded, SAMPLE_RATE)?)
    }

    fn mask(&self, spec: &Spectrogram, mut stage: ModelStage) -> Result<Mask> {
        let pass = |shifted| WindowPlan::new(spec.frames(), self.window, self.offset, shifted);
        let plain = pass(false)?;
        let shifted = self.tta.then(|| pass(true)).transpose()?;
        let total = plain.count() + shifted.map_or(0, |plan| plan.count());

        let mut mask = self.run_pass(&plain, spec, 0, total, &mut stage)?;
        if let Some(shifted) = shifted {
            mask.average(&self.run_pass(&shifted, spec, plain.count(), total, &mut stage)?)?;
        }
        mask.adjust_aggression(self.aggression, self.bands.split_row(), self.accompaniment);
        if self.post_process {
            mask.merge_artifacts(POST_PROCESS_THRESHOLD);
        }
        Ok(mask)
    }

    /// The mask of every window of `plan`. `before` windows of `total` ran in an earlier pass; progress is reported
    /// after each batch but the very last.
    fn run_pass(
        &self,
        plan: &WindowPlan,
        spec: &Spectrogram,
        before: usize,
        total: usize,
        stage: &mut ModelStage,
    ) -> Result<Mask> {
        let peak = spec.peak();
        let mut mask = Mask::zeros(spec.rows(), spec.frames());
        let mut first = 0;
        while first < plan.count() {
            if stage.cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let size = (*stage.batch).clamp(1, plan.count() - first);
            let mut batch = SpecChunk::zeros([size, 2, spec.rows(), self.window]);
            for item in 0..size {
                plan.fill(spec, peak, first + item, batch.item_mut(item))?;
            }
            match stage.network.run(&batch) {
                Ok(output) => {
                    let expected = [size, 2, spec.rows(), plan.roi()];
                    if output.shape() != expected {
                        return Err(Error::Input(format!(
                            "the model returned a mask of shape {:?} instead of {expected:?}",
                            output.shape()
                        )));
                    }
                    for item in 0..size {
                        plan.place(output.item(item), first + item, &mut mask)?;
                    }
                    first += size;
                    let done = before + first;
                    if done < total {
                        (stage.progress)(done as f64 / total as f64);
                    }
                }
                Err(EngineError::OutOfMemory { message }) => *stage.batch = halved(size, message)?,
                Err(error) => return Err(Error::Model(error)),
            }
        }
        Ok(mask)
    }

    /// One stem at 44.1 kHz. The inverse can be up to a hop shorter than the input; the rest is silence.
    fn stem(&self, spec: Spectrogram, len: usize) -> Result<Pcm> {
        let channels = self.bands.merge(&spec)?;
        drop(spec);
        // Closer to the reference's soxr_hq than the band resampler: 47 against 42 dB at 32000 Hz.
        let mut stem = audio::at_core_rate(channels, self.rate)?;
        for channel in &mut stem.channels {
            channel.resize(len, 0.0);
        }
        Ok(stem)
    }
}

/// The registry's layout as the band maths takes it.
fn layout(known: &VrLayout, v5_1: bool) -> Layout {
    Layout {
        bins: known.bins as usize,
        sr: known.sr,
        pre_filter: fade(Some(known.pre_filter_start), Some(known.pre_filter_stop)),
        channel_mix: match (known.mid_side, known.mid_side_b2) {
            (true, _) => ChannelMix::MidSide,
            (_, true) => ChannelMix::MidSideB2,
            _ => ChannelMix::LeftRight,
        },
        v5_1,
        bands: known.bands.iter().map(band).collect(),
    }
}

fn band(known: &VrBand) -> Band {
    Band {
        sr: known.sr,
        hop: known.hl as usize,
        n_fft: known.n_fft as usize,
        crop_start: known.crop_start as usize,
        crop_stop: known.crop_stop as usize,
        highpass: fade(known.hpf_start, known.hpf_stop),
        lowpass: fade(known.lpf_start, known.lpf_stop),
        stereo_n: known.convert_channels == Some(ConvertChannels::StereoN),
    }
}

fn fade(start: Option<u32>, stop: Option<u32>) -> Option<Fade> {
    start.zip(stop).map(|(start, stop)| Fade {
        start: start as usize,
        stop: stop as usize,
    })
}
