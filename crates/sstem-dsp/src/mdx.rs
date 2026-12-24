//! MDX-Net chunk scheme, ported from audio-separator 0.49.1 (`MDXSeparator.demix` and `run_model` in
//! `architectures/mdx_separator.py`, `STFT` in `uvr_lib_v5/stft.py`). Every formula is recorded in
//! `fixtures/golden/mdx/params.json`.

use std::f64::consts::PI;

use crate::chunk::{CHANNELS, Overlap, Scheme};
use crate::stft::{Stft, hann_periodic};
use crate::{Error, Result};

/// Planes of the MDX-Net tensor: `channel * 2 + part`, so `[L re, L im, R re, R im]`.
pub const MDX_PLANES: usize = CHANNELS * 2;

/// `run_model` zeroes these lowest bins before the model and never restores them.
const ZEROED_BINS: usize = 3;

/// `numpy.hanning(len)` (symmetric, endpoints 0).
pub fn hanning(len: usize) -> Vec<f64> {
    if len == 1 {
        return vec![1.0];
    }
    let denom = (len - 1) as f64;
    // numpy's own form: n = arange(1 - M, M, 2), 0.5 + 0.5 cos(pi n / (M - 1)).
    (0..len)
        .map(|k| 0.5 + 0.5 * (PI * (2.0 * k as f64 - denom) / denom).cos())
        .collect()
}

/// MDX-Net scheme: the mix is framed by `n_fft / 2` zeros in front and padding behind, every chunk is full length
/// (zero-padded past the end), weights are `numpy.hanning` of the part that lies inside the padded mix, and the
/// trimmed edges are cropped off. Tensor `[batch, 4, dim_f, dim_t]`; bins above `dim_f` are dropped on the way
/// in and come back as zeros.
#[derive(Clone)]
pub struct Mdx {
    stft: Stft,
    dim_f: usize,
    dim_t: usize,
    chunk_size: usize,
    trim: usize,
    gen_size: usize,
    step: usize,
    windowed: bool,
    window: Vec<f64>,
    parts: Vec<Vec<f32>>,
    full: Vec<f32>,
    waves: Vec<Vec<f32>>,
}

impl Mdx {
    /// `dim_t` is the frames per chunk (audio-separator's `segment_size`); `overlap` is in `0..1` (0.25 in
    /// audio-separator; 0 means unweighted).
    pub fn new(n_fft: usize, hop: usize, dim_f: usize, dim_t: usize, overlap: f64) -> Result<Self> {
        let stft = Stft::new(n_fft, hop, hann_periodic(n_fft))?;
        if dim_f == 0 || dim_f > stft.freq_bins() {
            return Err(Error::InvalidParameter(
                "dim_f must be in 1..=n_fft / 2 + 1",
            ));
        }
        let chunk_size = hop * dim_t.saturating_sub(1);
        let trim = n_fft / 2;
        if chunk_size <= 2 * trim {
            return Err(Error::InvalidParameter(
                "hop * (dim_t - 1) must exceed 2 * (n_fft / 2)",
            ));
        }
        if !(0.0..1.0).contains(&overlap) {
            return Err(Error::InvalidParameter("overlap must be in 0..1"));
        }
        // Python's int() truncates.
        let step = ((1.0 - overlap) * chunk_size as f64) as usize;
        if step == 0 {
            return Err(Error::InvalidParameter("overlap leaves a zero step"));
        }
        let windowed = overlap != 0.0;
        let bins = stft.freq_bins();
        Ok(Self {
            stft,
            dim_f,
            dim_t,
            chunk_size,
            trim,
            gen_size: chunk_size - 2 * trim,
            step,
            windowed,
            window: weights(windowed, chunk_size),
            parts: vec![vec![0.0; chunk_size]; CHANNELS],
            full: vec![0.0; bins * CHANNELS * dim_t * 2],
            waves: vec![Vec::new(); CHANNELS],
        })
    }

    pub fn step(&self) -> usize {
        self.step
    }
}

fn weights(windowed: bool, len: usize) -> Vec<f64> {
    if windowed {
        hanning(len)
    } else {
        vec![1.0; len]
    }
}

impl Scheme for Mdx {
    fn chunk_size(&self) -> usize {
        self.chunk_size
    }

    fn starts(&self, len: usize) -> Vec<usize> {
        (0..self.buffer_len(len)).step_by(self.step).collect()
    }

    fn item_shape(&self, _len: usize) -> [usize; 3] {
        [MDX_PLANES, self.dim_f, self.dim_t]
    }

    /// `trim` zeros, the mix, then `gen_size + trim - len % gen_size` zeros.
    fn buffer_len(&self, len: usize) -> usize {
        self.trim + len + self.gen_size + self.trim - len % self.gen_size
    }

    fn analyse(
        &mut self,
        audio: &[&[f32]],
        _len: usize,
        start: usize,
        out: &mut [f32],
    ) -> Result<()> {
        for (part, wave) in self.parts.iter_mut().zip(audio) {
            for (i, slot) in part.iter_mut().enumerate() {
                // Padded-mix position start + i holds mix sample start + i - trim, else zero.
                *slot = (start + i)
                    .checked_sub(self.trim)
                    .and_then(|j| wave.get(j))
                    .copied()
                    .unwrap_or(0.0);
            }
        }
        let parts: Vec<&[f32]> = self.parts.iter().map(Vec::as_slice).collect();
        self.stft.forward(&parts, &mut self.full)?;
        let (dim_f, frames) = (self.dim_f, self.dim_t);
        for c in 0..CHANNELS {
            for part in 0..2 {
                for f in 0..dim_f {
                    let row = ((c * 2 + part) * dim_f + f) * frames;
                    for (t, slot) in out[row..row + frames].iter_mut().enumerate() {
                        *slot = if f < ZEROED_BINS {
                            0.0
                        } else {
                            self.full[((f * CHANNELS + c) * frames + t) * 2 + part]
                        };
                    }
                }
            }
        }
        Ok(())
    }

    fn synthesise(
        &mut self,
        _len: usize,
        start: usize,
        item: &[f32],
        acc: &mut Overlap,
    ) -> Result<()> {
        let (dim_f, frames) = (self.dim_f, self.dim_t);
        self.full.fill(0.0);
        for c in 0..CHANNELS {
            for part in 0..2 {
                for f in 0..dim_f {
                    let row = ((c * 2 + part) * dim_f + f) * frames;
                    for (t, &x) in item[row..row + frames].iter().enumerate() {
                        self.full[((f * CHANNELS + c) * frames + t) * 2 + part] = x;
                    }
                }
            }
        }
        self.stft.inverse(&self.full, frames, &mut self.waves)?;
        let actual = self.chunk_size.min(acc.counter.len() - start);
        let short;
        let window = if actual == self.chunk_size {
            &self.window
        } else {
            short = weights(self.windowed, actual);
            &short
        };
        // numpy multiplies the float32 output by the float64 window and adds into float32 buffers.
        for (result, wave) in acc.result.iter_mut().zip(&self.waves) {
            for ((r, &x), &w) in result[start..start + actual]
                .iter_mut()
                .zip(wave)
                .zip(window)
            {
                *r = (f64::from(*r) + f64::from(x) * w) as f32;
            }
        }
        for (n, &w) in acc.counter[start..start + actual].iter_mut().zip(window) {
            *n = (f64::from(*n) + w) as f32;
        }
        Ok(())
    }

    /// `result / divider` cropped to the mix; no epsilon, as the divider is only zero inside the trimmed edges.
    fn finish(&self, len: usize, acc: Overlap) -> Vec<Vec<f32>> {
        let range = self.trim..self.trim + len;
        acc.result
            .iter()
            .map(|channel| {
                channel[range.clone()]
                    .iter()
                    .zip(&acc.counter[range.clone()])
                    .map(|(r, n)| r / n)
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChunkScheme;

    /// The scaled golden set's geometry (fixtures/golden/mdx/params.json).
    fn scaled(overlap: f64) -> Mdx {
        Mdx::new(256, 64, 96, 32, overlap).unwrap()
    }

    #[test]
    fn starts_match_params_json() {
        assert_eq!(scaled(0.25).starts(4400), [0, 1488, 2976, 4464]);
        assert_eq!(scaled(0.5).starts(4400), [0, 992, 1984, 2976, 3968, 4960]);
        assert_eq!(scaled(0.25).starts(700), [0, 1488]);
    }

    #[test]
    fn hanning_matches_numpy() {
        // numpy.hanning(5) and numpy.hanning(1)
        let expected = [0.0, 0.5, 1.0, 0.5, 0.0];
        for (a, b) in hanning(5).iter().zip(expected) {
            assert!((a - b).abs() < 1e-15, "{a} vs {b}");
        }
        assert_eq!(hanning(1), [1.0]);
    }

    #[test]
    fn rejects_bad_geometry() {
        assert!(Mdx::new(256, 64, 200, 32, 0.25).is_err());
        assert!(Mdx::new(256, 64, 96, 4, 0.25).is_err());
        assert!(Mdx::new(256, 64, 96, 32, 1.0).is_err());
    }

    #[test]
    fn tensor_shape_and_zeroed_bins() {
        let len = 4400;
        let wave: Vec<f32> = (0..len).map(|i| (i as f32 * 0.05).sin()).collect();
        let plan = ChunkScheme::from(scaled(0.25)).plan(len);
        assert_eq!(plan.batch_shape(2), [2, 4, 96, 32]);
        let spec = plan.analyser().analyse(&[&wave, &wave], 1..3).unwrap();
        let (planes, _) = spec.item(0).as_chunks::<{ 96 * 32 }>();
        for plane in planes {
            assert!(plane[..ZEROED_BINS * 32].iter().all(|&x| x == 0.0));
            assert!(plane[ZEROED_BINS * 32..].iter().any(|&x| x != 0.0));
        }
    }
}
