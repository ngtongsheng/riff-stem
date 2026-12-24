//! `librosa.stft` and `librosa.istft` with their defaults: periodic Hann window, `center=True`, zero padding, `f64` maths.

use std::f64::consts::PI;
use std::sync::Arc;

use realfft::num_complex::Complex64;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use crate::Result;

pub(super) struct BandStft {
    hop: usize,
    window: Vec<f64>,
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
}

impl BandStft {
    pub(super) fn new(n_fft: usize, hop: usize) -> Self {
        let mut planner = RealFftPlanner::new();
        Self {
            hop,
            window: (0..n_fft)
                .map(|n| 0.5 - 0.5 * (2.0 * PI * n as f64 / n_fft as f64).cos())
                .collect(),
            forward: planner.plan_fft_forward(n_fft),
            inverse: planner.plan_fft_inverse(n_fft),
        }
    }

    pub(super) fn frames(&self, samples: usize) -> usize {
        samples / self.hop + 1
    }

    /// Calls `store` with the bins of each of the first `frames` frames.
    pub(super) fn forward(
        &self,
        signal: &[f32],
        frames: usize,
        mut store: impl FnMut(usize, &[Complex64]),
    ) -> Result<()> {
        let pad = self.window.len() / 2;
        let mut input = self.forward.make_input_vec();
        let mut output = self.forward.make_output_vec();
        let mut scratch = self.forward.make_scratch_vec();
        for frame in 0..frames {
            for (n, (slot, window)) in input.iter_mut().zip(&self.window).enumerate() {
                let at = (frame * self.hop + n).checked_sub(pad);
                let sample = at.and_then(|i| signal.get(i)).copied().unwrap_or(0.0);
                *slot = window * f64::from(sample);
            }
            self.forward
                .process_with_scratch(&mut input, &mut output, &mut scratch)?;
            store(frame, &output);
        }
        Ok(())
    }

    /// `hop * (frames - 1)` samples. `load` fills the bins of a frame, which start at zero.
    pub(super) fn inverse(
        &self,
        frames: usize,
        mut load: impl FnMut(usize, &mut [Complex64]),
    ) -> Result<Vec<f64>> {
        let n_fft = self.window.len();
        let mut input = self.inverse.make_input_vec();
        let mut output = self.inverse.make_output_vec();
        let mut scratch = self.inverse.make_scratch_vec();
        let full = n_fft + self.hop * frames.saturating_sub(1);
        let mut wave = vec![0.0; full];
        let mut envelope = vec![0.0; full];
        let scale = 1.0 / n_fft as f64;
        for frame in 0..frames {
            input.fill(Complex64::default());
            load(frame, &mut input);
            // numpy's irfft ignores the imaginary parts of the DC and Nyquist bins.
            input[0].im = 0.0;
            input[n_fft / 2].im = 0.0;
            self.inverse
                .process_with_scratch(&mut input, &mut output, &mut scratch)?;
            let span = frame * self.hop..frame * self.hop + n_fft;
            for (((sample, sum), value), window) in wave[span.clone()]
                .iter_mut()
                .zip(&mut envelope[span])
                .zip(&output)
                .zip(&self.window)
            {
                *sample += window * value * scale;
                *sum += window * window;
            }
        }
        let pad = n_fft / 2;
        Ok(wave[pad..full - pad]
            .iter()
            .zip(&envelope[pad..full - pad])
            .map(|(sample, sum)| {
                if *sum > f64::MIN_POSITIVE {
                    sample / sum
                } else {
                    *sample
                }
            })
            .collect())
    }
}
