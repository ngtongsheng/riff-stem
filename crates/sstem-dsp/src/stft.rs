//! STFT/iSTFT matching `torch.stft`/`torch.istft` with `center=True`, reflect padding, `normalized=False`,
//! `onesided=True`, and the model spectrogram layout `[freq * channels + channel, frame, re/im]`.

use std::f64::consts::PI;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

use crate::{Error, Result};

/// `torch.hann_window(len)` (periodic).
pub fn hann_periodic(len: usize) -> Vec<f32> {
    (0..len)
        .map(|n| (0.5 - 0.5 * (2.0 * PI * n as f64 / len as f64).cos()) as f32)
        .collect()
}

#[derive(Clone)]
pub struct Stft {
    n_fft: usize,
    hop: usize,
    window: Vec<f32>,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    frame: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    overlap: Vec<f32>,
    envelope: Vec<f32>,
}

impl Stft {
    pub fn new(n_fft: usize, hop: usize, window: Vec<f32>) -> Result<Self> {
        if n_fft < 2 {
            return Err(Error::InvalidParameter("n_fft must be at least 2"));
        }
        if hop == 0 || hop > n_fft {
            return Err(Error::InvalidParameter("hop must be in 1..=n_fft"));
        }
        if window.len() != n_fft {
            return Err(Error::WindowLength {
                expected: n_fft,
                got: window.len(),
            });
        }
        // Steady-state envelope over one hop; a zero here makes the iSTFT divide by zero (torch's NOLA check).
        let steady_min = (0..hop)
            .map(|k| {
                (k..n_fft)
                    .step_by(hop)
                    .map(|i| window[i] * window[i])
                    .sum::<f32>()
            })
            .fold(f32::INFINITY, f32::min);
        if steady_min <= 1e-11 {
            return Err(Error::ZeroEnvelope);
        }
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(n_fft);
        let inverse = planner.plan_fft_inverse(n_fft);
        let scratch_len = forward.get_scratch_len().max(inverse.get_scratch_len());
        Ok(Self {
            n_fft,
            hop,
            window,
            frame: forward.make_input_vec(),
            spectrum: forward.make_output_vec(),
            scratch: vec![Complex::default(); scratch_len],
            forward,
            inverse,
            overlap: Vec::new(),
            envelope: Vec::new(),
        })
    }

    pub fn n_fft(&self) -> usize {
        self.n_fft
    }

    pub fn hop(&self) -> usize {
        self.hop
    }

    pub fn freq_bins(&self) -> usize {
        self.n_fft / 2 + 1
    }

    /// Frames produced for `samples` input samples (`center=True`).
    pub fn frames(&self, samples: usize) -> usize {
        samples / self.hop + 1
    }

    /// Samples `inverse` returns for `frames` frames (`length=None`).
    pub fn inverse_len(&self, frames: usize) -> usize {
        self.hop * frames.saturating_sub(1)
    }

    /// Shortest input reflect padding accepts (torch requires pad < length).
    pub fn min_len(&self) -> usize {
        self.n_fft / 2 + 1
    }

    /// Forward STFT of equal-length channels into `out`, laid out `[freq * channels + channel, frame, 2]`.
    pub fn forward(&mut self, channels: &[&[f32]], out: &mut [f32]) -> Result<()> {
        let len = equal_len(channels)?;
        if len < self.min_len() {
            return Err(Error::TooShort {
                len,
                min: self.min_len(),
            });
        }
        let count = channels.len();
        let frames = self.frames(len);
        let expected = self.freq_bins() * count * frames * 2;
        if out.len() != expected {
            return Err(Error::BufferLength {
                expected,
                got: out.len(),
            });
        }
        let pad = (self.n_fft / 2) as isize;
        let last = len as isize - 1;
        for (c, wave) in channels.iter().enumerate() {
            for t in 0..frames {
                let origin = (t * self.hop) as isize - pad;
                for (i, (slot, w)) in self.frame.iter_mut().zip(&self.window).enumerate() {
                    let p = origin + i as isize;
                    let p = if p < 0 {
                        -p
                    } else if p > last {
                        2 * last - p
                    } else {
                        p
                    };
                    *slot = wave[p as usize] * w;
                }
                self.forward.process_with_scratch(
                    &mut self.frame,
                    &mut self.spectrum,
                    &mut self.scratch,
                )?;
                for (f, bin) in self.spectrum.iter().enumerate() {
                    let at = ((f * count + c) * frames + t) * 2;
                    out[at] = bin.re;
                    out[at + 1] = bin.im;
                }
            }
        }
        Ok(())
    }

    /// Inverse STFT of a `[freq * channels + channel, frame, 2]` spectrogram. Each `out` channel is resized to
    /// `inverse_len(frames)`; `out.len()` is the channel count.
    pub fn inverse(&mut self, spec: &[f32], frames: usize, out: &mut [Vec<f32>]) -> Result<()> {
        let count = out.len();
        let bins = self.freq_bins();
        let expected = bins * count * frames * 2;
        if spec.len() != expected {
            return Err(Error::BufferLength {
                expected,
                got: spec.len(),
            });
        }
        let full = self.n_fft + self.hop * frames.saturating_sub(1);
        self.envelope.clear();
        self.envelope.resize(full, 0.0);
        for t in 0..frames {
            let origin = t * self.hop;
            for (e, w) in self.envelope[origin..origin + self.n_fft]
                .iter_mut()
                .zip(&self.window)
            {
                *e += w * w;
            }
        }
        let scale = 1.0 / self.n_fft as f32;
        let pad = self.n_fft / 2;
        let out_len = self.inverse_len(frames);
        for (c, wave) in out.iter_mut().enumerate() {
            self.overlap.clear();
            self.overlap.resize(full, 0.0);
            for t in 0..frames {
                for (f, bin) in self.spectrum.iter_mut().enumerate() {
                    let at = ((f * count + c) * frames + t) * 2;
                    *bin = Complex::new(spec[at], spec[at + 1]);
                }
                // A real signal's DC (and even-length Nyquist) bins are real; irfft ignores their imaginary parts.
                self.spectrum[0].im = 0.0;
                if self.n_fft.is_multiple_of(2) {
                    self.spectrum[bins - 1].im = 0.0;
                }
                self.inverse.process_with_scratch(
                    &mut self.spectrum,
                    &mut self.frame,
                    &mut self.scratch,
                )?;
                let origin = t * self.hop;
                for ((acc, x), w) in self.overlap[origin..origin + self.n_fft]
                    .iter_mut()
                    .zip(&self.frame)
                    .zip(&self.window)
                {
                    *acc += x * scale * w;
                }
            }
            wave.clear();
            wave.extend(
                self.overlap[pad..pad + out_len]
                    .iter()
                    .zip(&self.envelope[pad..pad + out_len])
                    .map(|(x, e)| x / e),
            );
        }
        Ok(())
    }
}

pub(crate) fn equal_len(channels: &[&[f32]]) -> Result<usize> {
    let len = channels.first().map_or(0, |c| c.len());
    if channels.iter().any(|c| c.len() != len) {
        return Err(Error::ChannelLength);
    }
    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hann_matches_torch_periodic_definition() {
        let w = hann_periodic(4);
        let expected = [0.0, 0.5, 1.0, 0.5];
        for (a, b) in w.iter().zip(expected) {
            assert!((a - b).abs() < 1e-7);
        }
    }

    #[test]
    fn rejects_window_of_wrong_length() {
        assert!(matches!(
            Stft::new(8, 2, hann_periodic(4)),
            Err(Error::WindowLength { .. })
        ));
    }

    #[test]
    fn rejects_hop_that_leaves_gaps() {
        // Hann with hop = n_fft has a zero envelope at every frame start.
        assert!(matches!(
            Stft::new(8, 8, hann_periodic(8)),
            Err(Error::ZeroEnvelope)
        ));
    }

    #[test]
    fn rejects_input_too_short_for_reflect_pad() {
        let mut stft = Stft::new(8, 2, hann_periodic(8)).unwrap();
        let wave = [0.0f32; 4];
        let mut out = vec![0.0; 5 * 3 * 2];
        assert!(matches!(
            stft.forward(&[&wave], &mut out),
            Err(Error::TooShort { len: 4, min: 5 })
        ));
    }

    #[test]
    fn round_trip_reproduces_input() {
        let mut stft = Stft::new(16, 4, hann_periodic(16)).unwrap();
        let left: Vec<f32> = (0..64).map(|i| (i as f32 * 0.3).sin()).collect();
        let right: Vec<f32> = (0..64).map(|i| (i as f32 * 0.7).cos()).collect();
        let frames = stft.frames(64);
        let mut spec = vec![0.0; stft.freq_bins() * 2 * frames * 2];
        stft.forward(&[&left, &right], &mut spec).unwrap();
        let mut out = vec![Vec::new(), Vec::new()];
        stft.inverse(&spec, frames, &mut out).unwrap();
        assert_eq!(out[0].len(), 64);
        for (got, want) in out.iter().zip([&left, &right]) {
            for (a, b) in got.iter().zip(want.iter()) {
                assert!((a - b).abs() < 1e-5, "{a} vs {b}");
            }
        }
    }
}
