//! Two-channel complex spectrogram.

use realfft::num_complex::Complex32;

/// Row-major `[channel, row, frame]`, UVR's `(2, bins, frames)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrogram {
    rows: usize,
    frames: usize,
    values: Vec<Complex32>,
}

impl Spectrogram {
    pub fn zeros(rows: usize, frames: usize) -> Self {
        Self {
            rows,
            frames,
            values: vec![Complex32::default(); 2 * rows * frames],
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn values(&self) -> &[Complex32] {
        &self.values
    }

    pub fn values_mut(&mut self) -> &mut [Complex32] {
        &mut self.values
    }

    /// Largest magnitude of both channels.
    pub fn peak(&self) -> f32 {
        self.values.iter().fold(0.0, |peak, z| peak.max(z.norm()))
    }

    pub(super) fn channel(&self, channel: usize) -> &[Complex32] {
        let len = self.rows * self.frames;
        &self.values[channel * len..(channel + 1) * len]
    }

    pub(super) fn channels_mut(&mut self) -> [&mut [Complex32]; 2] {
        let (left, right) = self.values.split_at_mut(self.rows * self.frames);
        [left, right]
    }
}
