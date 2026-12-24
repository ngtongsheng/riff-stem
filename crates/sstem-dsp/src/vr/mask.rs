//! Steps between the network's mask and the two stems (`adjust_aggr`, `merge_artifacts` and `postprocess`).

use super::spectrogram::Spectrogram;
use crate::{Error, Result};

/// `merge_artifacts` keeps runs longer than this many frames.
const MIN_RUN: usize = 64;
const FADE: usize = 32;

/// The primary stem's share of each spectrogram value, row-major `[channel, row, frame]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    rows: usize,
    frames: usize,
    values: Vec<f32>,
}

impl Mask {
    pub fn zeros(rows: usize, frames: usize) -> Self {
        Self {
            rows,
            frames,
            values: vec![0.0; 2 * rows * frames],
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }

    pub fn values_mut(&mut self) -> &mut [f32] {
        &mut self.values
    }

    /// Averages with the mask of the test-time augmentation pass.
    pub fn average(&mut self, other: &Mask) -> Result<()> {
        self.check_shape(other.rows, other.frames)?;
        for (value, other) in self.values.iter_mut().zip(&other.values) {
            *value = (*value + other) * 0.5;
        }
        Ok(())
    }

    /// `adjust_aggr`: raises the mask to a power set by `aggression` (UVR's -100 to 100). Rows below `split_row` get a
    /// third of the change. `accompaniment` says whether the primary stem is one, such as the instrumental; the
    /// reference uses `1 - aggression` for all others. Aggression 0 changes nothing for either.
    pub fn adjust_aggression(&mut self, aggression: i32, split_row: usize, accompaniment: bool) {
        if aggression == 0 || self.values.is_empty() {
            return;
        }
        let change = f64::from(aggression) / 100.0 * 2.0;
        let change = if accompaniment { change } else { 1.0 - change };
        let low_power = (1.0 + change / 3.0) as f32;
        let high_power = (1.0 + change) as f32;
        for (row, values) in self.values.chunks_exact_mut(self.frames).enumerate() {
            let power = if row % self.rows < split_row {
                low_power
            } else {
                high_power
            };
            values
                .iter_mut()
                .for_each(|value| *value = value.powf(power));
        }
    }

    /// `merge_artifacts`: where every row stays above `threshold` for more than 64 frames, the mask is faded up to 1.
    /// Without such a run the mask is unchanged, as in the reference, which catches its own error when no frame passes.
    pub fn merge_artifacts(&mut self, threshold: f32) {
        if self.values.is_empty() {
            return;
        }
        let mut lowest = vec![f32::INFINITY; self.frames];
        for row in self.values.chunks_exact(self.frames) {
            for (low, value) in lowest.iter_mut().zip(row) {
                *low = low.min(*value);
            }
        }
        let weight = artifact_weight(&lowest, threshold);
        for row in self.values.chunks_exact_mut(self.frames) {
            for (value, weight) in row.iter_mut().zip(&weight) {
                *value += weight * (1.0 - *value);
            }
        }
    }

    /// The primary stem's spectrogram.
    pub fn primary(&self, spec: &Spectrogram) -> Result<Spectrogram> {
        self.scale(spec, |mask| mask)
    }

    /// The secondary stem's spectrogram: what the primary leaves.
    pub fn secondary(&self, spec: &Spectrogram) -> Result<Spectrogram> {
        self.scale(spec, |mask| 1.0 - mask)
    }

    fn scale(&self, spec: &Spectrogram, share: fn(f32) -> f32) -> Result<Spectrogram> {
        self.check_shape(spec.rows(), spec.frames())?;
        // The reference zeroes values that are not finite: a negative exponent sends a zero mask to infinity.
        let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
        let mut stem = spec.clone();
        for (value, mask) in stem.values_mut().iter_mut().zip(&self.values) {
            let share = share(*mask);
            value.re = finite(value.re * share);
            value.im = finite(value.im * share);
        }
        Ok(stem)
    }

    fn check_shape(&self, rows: usize, frames: usize) -> Result<()> {
        if (rows, frames) == (self.rows, self.frames) {
            Ok(())
        } else {
            Err(Error::BufferLength {
                expected: self.values.len(),
                got: 2 * rows * frames,
            })
        }
    }
}

/// Per-frame weight: 1 inside each long run, with linear fades of 32 frames at its edges.
fn artifact_weight(lowest: &[f32], threshold: f32) -> Vec<f32> {
    let mut weight = vec![0.0; lowest.len()];
    let mut previous_end = None;
    for (first, end) in long_runs(lowest, threshold) {
        // A run that starts right after the last one reaches back into it.
        let start = match previous_end {
            Some(previous) if first - previous < FADE => previous - 2 * FADE,
            _ => first,
        };
        let mut solid = start;
        if start != 0 {
            for step in 0..FADE {
                weight[start + step] = fade(step);
            }
            solid += FADE;
        }
        for step in 0..FADE {
            weight[end - 1 - step] = fade(step);
        }
        weight[solid..end - FADE].fill(1.0);
        previous_end = Some(end);
    }
    weight
}

/// `numpy.linspace(0, 1, 32)[step]`.
fn fade(step: usize) -> f32 {
    (step as f64 / (FADE - 1) as f64) as f32
}

/// First and last frame of every run above `threshold` that is long enough.
fn long_runs(lowest: &[f32], threshold: f32) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (frame, _) in lowest
        .iter()
        .enumerate()
        .filter(|(_, low)| **low > threshold)
    {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == frame => *last = frame,
            _ => runs.push((frame, frame)),
        }
    }
    runs.retain(|(first, last)| last - first > MIN_RUN);
    runs
}
