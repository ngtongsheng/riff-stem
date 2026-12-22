//! Band split and merge (`loading_mix`, `wave_to_spectrogram`, `combine_spectrograms` and `cmb_spectrogram_to_wave`).

use realfft::num_complex::{Complex32, Complex64};

use super::layout::{Band, ChannelMix, Layout};
use super::resample::resample;
use super::spectrogram::Spectrogram;
use super::stft::BandStft;
use crate::{Error, Result};

/// `[left, right]`.
pub type StereoWave = [Vec<f32>; 2];

/// Splits stereo audio into a layout's combined spectrogram and merges it back.
pub struct VrBands {
    layout: Layout,
    stfts: Vec<BandStft>,
    /// Gain of each combined row on the way in.
    pre_gains: Vec<f64>,
}

impl VrBands {
    pub fn new(layout: Layout) -> Result<Self> {
        layout.validate()?;
        Ok(Self {
            stfts: layout
                .bands
                .iter()
                .map(|band| BandStft::new(band.n_fft, band.hop))
                .collect(),
            pre_gains: pre_filter_gains(&layout),
            layout,
        })
    }

    /// Rows of the combined spectrogram.
    pub fn rows(&self) -> usize {
        self.layout.bins + 1
    }

    /// The first row that takes the full aggression exponent (`split_bin`).
    pub fn split_row(&self) -> usize {
        self.layout.bands[0].crop_stop
    }

    /// Combined spectrogram of a wave at `sr`.
    pub fn split(&self, wave: &StereoWave, sr: u32) -> Result<Spectrogram> {
        self.combine(&self.band_waves(wave, sr)?)
    }

    /// Per-band waves, lowest band first: the top band is the input at the model rate, each lower band is resampled from
    /// the band above it.
    pub fn band_waves(&self, wave: &StereoWave, sr: u32) -> Result<Vec<StereoWave>> {
        if wave[0].len() != wave[1].len() {
            return Err(Error::ChannelLength);
        }
        let mut waves: Vec<StereoWave> = Vec::with_capacity(self.layout.bands.len());
        let mut above = sr;
        for band in self.layout.bands.iter().rev() {
            let source = waves.last().unwrap_or(wave);
            waves.push(resample_f32(source, above, band.sr)?);
            above = band.sr;
        }
        waves.reverse();
        Ok(waves)
    }

    /// STFTs the band waves and stacks each band's cropped rows, cut to the shortest band.
    pub fn combine(&self, waves: &[StereoWave]) -> Result<Spectrogram> {
        if waves.len() != self.stfts.len() {
            return Err(Error::InvalidParameter("one wave per VR band is needed"));
        }
        let frames = self
            .stfts
            .iter()
            .zip(waves)
            .map(|(stft, wave)| stft.frames(wave[0].len().min(wave[1].len())))
            .min()
            .unwrap_or(0);
        let mut combined = Spectrogram::zeros(self.rows(), frames);
        let mut first_row = 0;
        for ((band, stft), wave) in self.layout.bands.iter().zip(&self.stfts).zip(waves) {
            let rows = first_row..first_row + band.crop_stop - band.crop_start;
            let mixed = self.mix(wave);
            let [left, right] = combined
                .channels_mut()
                .map(|channel| &mut channel[rows.start * frames..rows.end * frames]);
            for (target, signal) in [&mut *left, &mut *right].into_iter().zip(&mixed) {
                stft.forward(signal, frames, |frame, bins| {
                    let bins = &bins[band.crop_start..band.crop_stop];
                    for (row, (bin, gain)) in
                        bins.iter().zip(&self.pre_gains[rows.clone()]).enumerate()
                    {
                        target[row * frames + frame] = narrow(bin * gain);
                    }
                })?;
            }
            if self.converts(band) {
                for (l, r) in left.iter_mut().zip(right) {
                    (*l, *r) = ((*l + *r * 0.25) / 0.9375, (*r + *l * 0.25) / 0.9375);
                }
            }
            first_row = rows.end;
        }
        Ok(combined)
    }

    /// Cuts a combined spectrogram back into bands, filters the band edges, inverts each band and sums them, resampling
    /// upward band by band. Returns `hop * (frames - 1)` samples of the top band, at the model rate.
    pub fn merge(&self, spec: &Spectrogram) -> Result<StereoWave> {
        if spec.rows() != self.rows() {
            return Err(Error::BufferLength {
                expected: 2 * self.rows() * spec.frames(),
                got: spec.values().len(),
            });
        }
        let frames = spec.frames();
        let bands = &self.layout.bands;
        let mut wave = [Vec::new(), Vec::new()];
        let mut first_row = 0;
        for (i, (band, stft)) in bands.iter().zip(&self.stfts).enumerate() {
            let next = bands.get(i + 1);
            let gains: Vec<f64> = (band.crop_start..band.crop_stop)
                .map(|bin| {
                    // UVR never high-passes the bottom band of several, nor low-passes the top one.
                    let high = band.highpass.filter(|_| i > 0 || next.is_none());
                    let low = band.lowpass.filter(|_| next.is_some());
                    high.map_or(1.0, |fade| fade.highpass_gain(bin))
                        * low.map_or(1.0, |fade| fade.lowpass_gain(bin))
                })
                .collect();
            let invert = |channel: usize| {
                let rows = &spec.channel(channel)[first_row * frames..];
                stft.inverse(frames, |frame, bins| {
                    let bins = &mut bins[band.crop_start..band.crop_stop];
                    for (row, (bin, gain)) in bins.iter_mut().zip(&gains).enumerate() {
                        *bin = widen(rows[row * frames + frame]) * gain;
                    }
                })
            };
            let mut part = [invert(0)?, invert(1)?];
            self.unmix(band, &mut part);
            if i == 0 {
                wave = part;
            } else {
                for (sum, add) in wave.iter_mut().zip(part) {
                    sum.iter_mut().zip(add).for_each(|(a, b)| *a += b);
                }
            }
            if let Some(next) = next {
                for channel in &mut wave {
                    *channel = resample(channel, band.sr, next.sr)?;
                }
            }
            first_row += band.crop_stop - band.crop_start;
        }
        Ok(wave.map(|channel| to_f32(&channel)))
    }

    fn converts(&self, band: &Band) -> bool {
        self.layout.v5_1 && band.stereo_n
    }

    fn mix(&self, [left, right]: &StereoWave) -> StereoWave {
        let both =
            |mix: fn(f32, f32) -> f32| left.iter().zip(right).map(|(l, r)| mix(*l, *r)).collect();
        match self.layout.channel_mix {
            _ if self.layout.v5_1 => [left.clone(), right.clone()],
            ChannelMix::LeftRight => [left.clone(), right.clone()],
            ChannelMix::MidSide => [both(|l, r| (l + r) / 2.0), both(|l, r| l - r)],
            ChannelMix::MidSideB2 => [both(|l, r| r + l * 0.5), both(|l, r| l - r * 0.5)],
        }
    }

    /// Undoes `mix` or the v5.1 channel conversion on a band's inverted channels.
    fn unmix(&self, band: &Band, [first, second]: &mut [Vec<f64>; 2]) {
        let undo: fn(f64, f64) -> (f64, f64) = match self.layout.channel_mix {
            _ if self.converts(band) => |a, b| (a - b * 0.25, b - a * 0.25),
            _ if self.layout.v5_1 => return,
            ChannelMix::LeftRight => return,
            ChannelMix::MidSide => |a, b| (a + b / 2.0, a - b / 2.0),
            ChannelMix::MidSideB2 => |a, b| (b / 1.25 + 0.4 * a, a / 1.25 - 0.4 * b),
        };
        for (a, b) in first.iter_mut().zip(second) {
            (*a, *b) = undo(*a, *b);
        }
    }
}

fn pre_filter_gains(layout: &Layout) -> Vec<f64> {
    let mut gains = vec![1.0; layout.bins + 1];
    let Some(fade) = layout.pre_filter else {
        return gains;
    };
    if layout.v5_1 || layout.bands.len() == 1 {
        for (row, gain) in gains.iter_mut().enumerate() {
            *gain = fade.lowpass_gain(row);
        }
    } else {
        let mut previous = 1.0;
        for (step, gain) in gains[fade.start..fade.stop].iter_mut().enumerate().skip(1) {
            *gain = 10f64.powf(-(step as f64) * (3.5 - previous) / 20.0);
            previous = *gain;
        }
    }
    gains
}

fn resample_f32(wave: &StereoWave, from: u32, to: u32) -> Result<StereoWave> {
    let [left, right] = wave;
    if from == to {
        return Ok(wave.clone());
    }
    let run = |channel: &[f32]| {
        let channel: Vec<f64> = channel.iter().map(|&s| f64::from(s)).collect();
        resample(&channel, from, to).map(|out| to_f32(&out))
    };
    Ok([run(left)?, run(right)?])
}

fn to_f32(samples: &[f64]) -> Vec<f32> {
    samples.iter().map(|&s| s as f32).collect()
}

fn widen(value: Complex32) -> Complex64 {
    Complex64::new(f64::from(value.re), f64::from(value.im))
}

fn narrow(value: Complex64) -> Complex32 {
    Complex32::new(value.re as f32, value.im as f32)
}
