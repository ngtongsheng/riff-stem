//! Band layout of a VR model (UVR's `modelparams`).

use crate::{Error, Result};

/// How a model splits the spectrum into bands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The combined spectrogram has `bins + 1` rows.
    pub bins: usize,
    /// The model's sample rate, which is also the top band's.
    pub sr: u32,
    /// Fade over the top rows of the combined spectrogram.
    pub pre_filter: Option<Fade>,
    /// Transform of the wave before the STFT. v5.1 models ignore it.
    pub channel_mix: ChannelMix,
    pub v5_1: bool,
    /// Lowest band first.
    pub bands: Vec<Band>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Band {
    pub sr: u32,
    pub hop: usize,
    pub n_fft: usize,
    /// STFT bins `crop_start..crop_stop` go into the combined spectrogram.
    pub crop_start: usize,
    pub crop_stop: usize,
    /// UVR's `hpf_start` and `hpf_stop`, with `start >= stop`; `None` when UVR has -1.
    pub highpass: Option<Fade>,
    /// UVR's `lpf_start` and `lpf_stop`, with `start < stop`.
    pub lowpass: Option<Fade>,
    /// UVR's `convert_channels: stereo_n`, applied to the band's spectrogram by v5.1 models only.
    pub stereo_n: bool,
}

/// Bins between which a filter fades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fade {
    pub start: usize,
    pub stop: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChannelMix {
    #[default]
    LeftRight,
    /// UVR's `mid_side`: `[(l + r) / 2, l - r]`.
    MidSide,
    /// UVR's `mid_side_b2`: `[r + l / 2, l - r / 2]`.
    MidSideB2,
}

impl Layout {
    /// Rejects layouts the band maths cannot handle.
    pub(super) fn validate(&self) -> Result<()> {
        let fail = |why| Err(Error::InvalidParameter(why));
        let Some(top) = self.bands.last() else {
            return fail("a VR layout needs at least one band");
        };
        if top.sr != self.sr {
            return fail("the top VR band must run at the model rate");
        }
        if self
            .pre_filter
            .is_some_and(|fade| !fade.rises_within(self.bins + 1))
        {
            return fail("the VR pre-filter is outside the combined spectrogram");
        }
        let mut rows = 0;
        for (i, band) in self.bands.iter().enumerate() {
            if band.sr == 0 || band.hop == 0 || band.n_fft < 2 || !band.n_fft.is_multiple_of(2) {
                return fail("a VR band needs a rate, a hop and an even n_fft");
            }
            if band.hop as u64 * u64::from(top.sr) != top.hop as u64 * u64::from(band.sr) {
                return fail("VR band hops must cover the same time");
            }
            if band.crop_start > band.crop_stop || band.crop_stop > band.bins() {
                return fail("a VR band crop is outside its spectrogram");
            }
            rows += band.crop_stop - band.crop_start;
            if i + 1 < self.bands.len() && band.lowpass.is_none() {
                return fail("a VR band below the top needs a low-pass");
            }
            if band
                .lowpass
                .is_some_and(|fade| !fade.rises_within(band.bins()))
            {
                return fail("a VR low-pass is outside its band");
            }
            if band
                .highpass
                .is_some_and(|f| f.stop == 0 || f.stop > f.start || f.start >= band.bins())
            {
                return fail("a VR high-pass is outside its band");
            }
        }
        if rows > self.bins {
            return fail("the VR bands have more rows than `bins`");
        }
        Ok(())
    }
}

impl Band {
    pub(super) fn bins(&self) -> usize {
        self.n_fft / 2 + 1
    }
}

impl Fade {
    fn rises_within(&self, bins: usize) -> bool {
        0 < self.start && self.start < self.stop && self.stop <= bins
    }

    /// Gain of `fft_lp_filter` at `bin`: 1 below `start`, 0 from `stop` up. v5.1's `get_lp_filter_mask` is the same
    /// curve.
    pub(super) fn lowpass_gain(&self, bin: usize) -> f64 {
        let above = (bin + 1).saturating_sub(self.start) as f64;
        (1.0 - above / (self.stop - self.start) as f64).max(0.0)
    }

    /// Gain of `fft_hp_filter` at `bin`: 1 above `start`, 0 up to `stop`. v5.1's `get_hp_filter_mask` is the same curve.
    /// UVR passes `hpf_stop - 1` as the stop bin, so bin `stop` is the last zero.
    pub(super) fn highpass_gain(&self, bin: usize) -> f64 {
        let above = bin.saturating_sub(self.stop) as f64;
        (above / (self.start + 1 - self.stop) as f64).min(1.0)
    }
}
