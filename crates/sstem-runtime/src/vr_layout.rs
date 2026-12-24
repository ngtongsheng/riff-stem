//! VR chunk parameters and the band layouts compiled into the binary (D2).

use std::sync::LazyLock;

use serde::Deserialize;

const LAYOUTS: &str = include_str!("../registry/vr-layouts.toml");

/// UVR's network sizes that are v5.1 without listing `nout` (D3).
const V5_1_ARCH_SIZES: [u32; 2] = [56817, 218409];

/// Chunk parameters of a VR model. `arch_size`, `nout` and `nout_lstm` size the network; `v5_1` selects the v5.1
/// network and DSP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VrChunk {
    pub layout: VrLayout,
    pub arch_size: u32,
    pub nout: Option<u32>,
    pub nout_lstm: Option<u32>,
    pub v5_1: bool,
}

/// How a VR model splits the spectrum into bands, as in UVR's `modelparams`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VrLayout {
    pub name: String,
    /// The combined spectrogram has `bins + 1` rows.
    pub bins: u32,
    /// The model's sample rate.
    pub sr: u32,
    pub pre_filter_start: u32,
    pub pre_filter_stop: u32,
    #[serde(default)]
    pub mid_side: bool,
    #[serde(default)]
    pub mid_side_b2: bool,
    /// Lowest band first.
    #[serde(rename = "band")]
    pub bands: Vec<VrBand>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VrBand {
    pub sr: u32,
    /// STFT hop length.
    pub hl: u32,
    pub n_fft: u32,
    pub crop_start: u32,
    pub crop_stop: u32,
    pub hpf_start: Option<u32>,
    pub hpf_stop: Option<u32>,
    pub lpf_start: Option<u32>,
    pub lpf_stop: Option<u32>,
    pub convert_channels: Option<ConvertChannels>,
}

/// The channel transforms v5.1 layouts apply to a band's spectrogram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConvertChannels {
    StereoN,
}

impl VrChunk {
    pub(crate) fn new(
        layout: &str,
        arch_size: u32,
        nout: Option<u32>,
        nout_lstm: Option<u32>,
    ) -> Result<Self, String> {
        static EMBEDDED: LazyLock<Result<Vec<VrLayout>, String>> =
            LazyLock::new(|| parse_layouts(LAYOUTS));
        let layouts = EMBEDDED.as_ref().map_err(Clone::clone)?;
        let layout = layouts
            .iter()
            .find(|known| known.name == layout)
            .ok_or_else(|| format!("unknown VR layout `{layout}`"))?
            .clone();
        Ok(Self {
            layout,
            arch_size,
            nout,
            nout_lstm,
            v5_1: V5_1_ARCH_SIZES.contains(&arch_size) || nout.is_some(),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layouts {
    layout: Vec<VrLayout>,
}

/// Parses and checks layouts so the DSP never meets a band it cannot handle.
fn parse_layouts(text: &str) -> Result<Vec<VrLayout>, String> {
    let Layouts { layout } = toml::from_str(text).map_err(|e| e.to_string())?;
    for known in &layout {
        known
            .validate()
            .map_err(|why| format!("VR layout `{}`: {why}", known.name))?;
    }
    Ok(layout)
}

impl VrLayout {
    fn validate(&self) -> Result<(), &'static str> {
        let Some(top) = self.bands.last() else {
            return Err("no bands");
        };
        if top.sr != self.sr {
            return Err("the top band must run at the model rate");
        }
        if !self.bands.is_sorted_by_key(|band| band.sr) {
            return Err("bands must go from the lowest sample rate up");
        }
        let count = self.bands.len();
        let mut rows = 0;
        for (i, band) in self.bands.iter().enumerate() {
            if band.crop_start > band.crop_stop || band.crop_stop > band.n_fft / 2 + 1 {
                return Err("a band crop is outside its spectrogram");
            }
            rows += u64::from(band.crop_stop - band.crop_start);
            if band.hpf_start.is_some() != band.hpf_stop.is_some()
                || band.lpf_start.is_some() != band.lpf_stop.is_some()
            {
                return Err("a band filter needs both its start and its stop");
            }
            // The merge low-passes every band below the top and high-passes every band above the bottom.
            if i + 1 < count && band.lpf_start.is_none() {
                return Err("a band below the top needs a low-pass");
            }
            if i > 0 && band.hpf_start.is_none() {
                return Err("a band above the bottom needs a high-pass");
            }
        }
        if rows > u64::from(self.bins) {
            return Err("the bands have more rows than `bins`");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_BANDS: &str = "[[layout]]
name = 'two'
bins = 8
sr = 200
pre_filter_start = 7
pre_filter_stop = 8

[[layout.band]]
sr = 100
hl = 4
n_fft = 16
crop_start = 0
crop_stop = 4
lpf_start = 2
lpf_stop = 3

[[layout.band]]
sr = 200
hl = 8
n_fft = 16
crop_start = 4
crop_stop = 8
hpf_start = 5
hpf_stop = 4
";

    #[test]
    fn a_broken_layout_is_rejected() {
        assert!(parse_layouts(TWO_BANDS).is_ok());
        for (good, bad) in [
            ("sr = 100", "sr = 300"),
            ("sr = 200\nhl", "sr = 150\nhl"),
            ("crop_stop = 8", "crop_stop = 10"),
            ("bins = 8", "bins = 7"),
            ("lpf_start = 2\nlpf_stop = 3\n", ""),
            ("hpf_start = 5\nhpf_stop = 4\n", ""),
            ("hpf_stop = 4\n", ""),
        ] {
            let text = TWO_BANDS.replacen(good, bad, 1);
            assert_ne!(text, TWO_BANDS, "{good}");
            assert!(parse_layouts(&text).is_err(), "{good} -> {bad}");
        }
    }

    #[test]
    fn an_unknown_layout_is_an_error() {
        let error = VrChunk::new("5band", 31191, None, None).unwrap_err();
        assert!(error.contains("unknown VR layout"), "{error}");
    }
}
