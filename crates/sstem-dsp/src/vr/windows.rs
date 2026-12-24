//! Windows of the magnitude spectrogram the network runs on (`make_padding` and `_execute` in `inference_vr`).

use super::mask::Mask;
use super::spectrogram::Spectrogram;
use crate::{Error, Result};

/// One pass over a spectrogram: windows of `window` frames, each of which yields a mask for its middle `roi` frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPlan {
    window: usize,
    roi: usize,
    pad_left: usize,
    /// Mask frames before the first spectrogram frame.
    lead: usize,
    count: usize,
}

impl WindowPlan {
    /// `offset` is the context the network drops on each side. The second pass of test-time augmentation
    /// (`shifted`) pads half a roi more on both sides; average its mask with the first pass's.
    pub fn new(frames: usize, window: usize, offset: usize, shifted: bool) -> Result<Self> {
        let roi = window.saturating_sub(2 * offset);
        if roi == 0 || !roi.is_multiple_of(2) {
            return Err(Error::InvalidParameter(
                "the VR window must be even and longer than twice the offset",
            ));
        }
        let lead = if shifted { roi / 2 } else { 0 };
        // The right side pads up to a whole roi, or by a full one when the frames already fit.
        let count = frames / roi + 1 + usize::from(shifted);
        Ok(Self {
            window,
            roi,
            pad_left: offset + lead,
            lead,
            count,
        })
    }

    /// Windows in this pass.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Mask frames the network returns per window.
    pub fn roi(&self) -> usize {
        self.roi
    }

    /// Writes window `index` as `[2, rows, window]` magnitudes divided by `peak`, the spectrogram's `peak()`.
    pub fn fill(&self, spec: &Spectrogram, peak: f32, index: usize, out: &mut [f32]) -> Result<()> {
        check_len(out.len(), 2 * spec.rows() * self.window)?;
        // The reference divides silence by zero and later turns the NaN stems into zeros; dividing by 1 also gives zeros.
        let peak = if peak > 0.0 { peak } else { 1.0 };
        let frames = spec.frames();
        let start = index * self.roi;
        for (row, target) in out.chunks_exact_mut(self.window).enumerate() {
            let source = &spec.values()[row * frames..(row + 1) * frames];
            for (t, slot) in target.iter_mut().enumerate() {
                let value = (start + t)
                    .checked_sub(self.pad_left)
                    .and_then(|frame| source.get(frame));
                *slot = value.map_or(0.0, |z| z.norm() / peak);
            }
        }
        Ok(())
    }

    /// Copies the network's `[2, rows, roi]` output for window `index` into `mask`, dropping padded frames.
    pub fn place(&self, output: &[f32], index: usize, mask: &mut Mask) -> Result<()> {
        check_len(output.len(), 2 * mask.rows() * self.roi)?;
        let frames = mask.frames();
        let start = index * self.roi;
        for (row, source) in output.chunks_exact(self.roi).enumerate() {
            let target = &mut mask.values_mut()[row * frames..(row + 1) * frames];
            for (t, value) in source.iter().enumerate() {
                let frame = (start + t).checked_sub(self.lead);
                if let Some(slot) = frame.and_then(|frame| target.get_mut(frame)) {
                    *slot = *value;
                }
            }
        }
        Ok(())
    }
}

fn check_len(got: usize, expected: usize) -> Result<()> {
    if got == expected {
        Ok(())
    } else {
        Err(Error::BufferLength { expected, got })
    }
}
