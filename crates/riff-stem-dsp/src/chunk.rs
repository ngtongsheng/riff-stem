//! Roformer chunking and overlap-add, ported from audio-separator 0.49.1
//! (`MDXCSeparator.demix` Roformer branch and `_roformer_chunk_starts` in `mdxc_separator.py`).

use std::f64::consts::PI;

use crate::stft::{Stft, equal_len};
use crate::{Error, Result};

/// Channels the Roformer spectrogram layout expects.
pub const CHANNELS: usize = 2;

/// Spectrograms for a batch of chunks, `[batch, freq * 2 + channel, frame, 2]` row-major (the ONNX graph IO).
#[derive(Debug, Clone, PartialEq)]
pub struct SpecChunk {
    batch: usize,
    rows: usize,
    frames: usize,
    data: Vec<f32>,
}

impl SpecChunk {
    pub fn zeros(batch: usize, rows: usize, frames: usize) -> Self {
        Self {
            batch,
            rows,
            frames,
            data: vec![0.0; batch * rows * frames * 2],
        }
    }

    pub fn from_vec(batch: usize, rows: usize, frames: usize, data: Vec<f32>) -> Result<Self> {
        let expected = batch * rows * frames * 2;
        if data.len() != expected {
            return Err(Error::BufferLength {
                expected,
                got: data.len(),
            });
        }
        Ok(Self {
            batch,
            rows,
            frames,
            data,
        })
    }

    pub fn shape(&self) -> [usize; 4] {
        [self.batch, self.rows, self.frames, 2]
    }

    pub fn batch(&self) -> usize {
        self.batch
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    pub fn as_slice(&self) -> &[f32] {
        &self.data
    }

    pub fn as_mut_slice(&mut self) -> &mut [f32] {
        &mut self.data
    }

    pub fn into_vec(self) -> Vec<f32> {
        self.data
    }

    /// One batch item, `[rows, frames, 2]`.
    pub fn item(&self, index: usize) -> &[f32] {
        let size = self.rows * self.frames * 2;
        &self.data[index * size..(index + 1) * size]
    }

    pub fn item_mut(&mut self, index: usize) -> &mut [f32] {
        let size = self.rows * self.frames * 2;
        &mut self.data[index * size..(index + 1) * size]
    }
}

/// `scipy.signal.windows.hamming(len)` (symmetric).
pub fn hamming_symmetric(len: usize) -> Vec<f32> {
    if len == 1 {
        return vec![1.0];
    }
    let denom = (len - 1) as f64;
    (0..len)
        .map(|n| (0.54 - 0.46 * (2.0 * PI * n as f64 / denom).cos()) as f32)
        .collect()
}

/// Chunk offsets covering `len` samples; the tail chunk is moved back to end at `len` instead of repeating.
pub fn chunk_starts(len: usize, chunk_size: usize, step: usize) -> Vec<usize> {
    let mut starts = Vec::new();
    for offset in (0..len).step_by(step) {
        if offset + chunk_size >= len {
            let tail = len.saturating_sub(chunk_size);
            if starts.last() != Some(&tail) {
                starts.push(tail);
            }
            break;
        }
        starts.push(offset);
    }
    starts
}

/// Splits stereo audio into chunks, runs STFT, the network and iSTFT per chunk, and overlap-adds the results
/// with symmetric Hamming weights divided by their sum.
pub struct Chunker {
    stft: Stft,
    chunk_size: usize,
    step: usize,
    batch_size: usize,
    weights: Vec<f32>,
    waves: Vec<Vec<f32>>,
}

impl Chunker {
    /// `frames_per_chunk` is the model's `inference.dim_t`; the chunk spans `hop * (frames_per_chunk - 1)` samples.
    pub fn new(
        stft: Stft,
        frames_per_chunk: usize,
        num_overlap: usize,
        batch_size: usize,
    ) -> Result<Self> {
        let chunk_size = stft.hop() * frames_per_chunk.saturating_sub(1);
        if chunk_size == 0 {
            return Err(Error::InvalidParameter(
                "frames_per_chunk must be at least 2",
            ));
        }
        if num_overlap == 0 || num_overlap > chunk_size {
            return Err(Error::InvalidParameter(
                "num_overlap must be in 1..=chunk size",
            ));
        }
        if batch_size == 0 {
            return Err(Error::InvalidParameter("batch_size must be at least 1"));
        }
        Ok(Self {
            stft,
            chunk_size,
            step: chunk_size / num_overlap,
            batch_size,
            weights: hamming_symmetric(chunk_size),
            waves: vec![Vec::new(); CHANNELS],
        })
    }

    pub fn chunk_size(&self) -> usize {
        self.chunk_size
    }

    pub fn step(&self) -> usize {
        self.step
    }

    /// Runs `network` over every chunk of `audio` (planar, `CHANNELS` channels) and returns the overlap-added
    /// output, same length as the input. Samples a short chunk's iSTFT does not reach stay zero, as in the
    /// reference.
    pub fn run<F>(&mut self, audio: &[&[f32]], mut network: F) -> Result<Vec<Vec<f32>>>
    where
        F: FnMut(&SpecChunk) -> Result<SpecChunk>,
    {
        if audio.len() != CHANNELS {
            return Err(Error::ChannelCount {
                expected: CHANNELS,
                got: audio.len(),
            });
        }
        let len = equal_len(audio)?;
        let mut result = vec![vec![0.0f32; len]; CHANNELS];
        let mut counter = vec![0.0f32; len];
        // Every chunk is full length except when the whole input is shorter than one chunk (a single chunk).
        let part_len = self.chunk_size.min(len);
        let frames = self.stft.frames(part_len);
        let rows = self.stft.freq_bins() * CHANNELS;
        let starts = chunk_starts(len, self.chunk_size, self.step);
        for batch in starts.chunks(self.batch_size) {
            let mut spec = SpecChunk::zeros(batch.len(), rows, frames);
            for (index, &start) in batch.iter().enumerate() {
                let parts: Vec<&[f32]> =
                    audio.iter().map(|c| &c[start..start + part_len]).collect();
                self.stft.forward(&parts, spec.item_mut(index))?;
            }
            let out = network(&spec)?;
            if out.shape() != spec.shape() {
                return Err(Error::SpecShape {
                    expected: spec.shape(),
                    got: out.shape(),
                });
            }
            for (index, &start) in batch.iter().enumerate() {
                self.stft
                    .inverse(out.item(index), frames, &mut self.waves)?;
                let safe_len = part_len.min(self.waves[0].len());
                let weights = &self.weights[..safe_len];
                for (acc, wave) in result.iter_mut().zip(&self.waves) {
                    for ((r, x), w) in acc[start..start + safe_len]
                        .iter_mut()
                        .zip(wave)
                        .zip(weights)
                    {
                        *r += x * w;
                    }
                }
                for (n, w) in counter[start..start + safe_len].iter_mut().zip(weights) {
                    *n += w;
                }
            }
        }
        for channel in &mut result {
            for (r, n) in channel.iter_mut().zip(&counter) {
                *r /= n.max(1e-10);
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stft::hann_periodic;

    fn chunker(num_overlap: usize, batch_size: usize) -> Chunker {
        // n_fft 32, hop 8, 17 frames per chunk: chunk 128 samples.
        let stft = Stft::new(32, 8, hann_periodic(32)).unwrap();
        Chunker::new(stft, 17, num_overlap, batch_size).unwrap()
    }

    fn stereo(len: usize) -> [Vec<f32>; 2] {
        [
            (0..len).map(|i| (i as f32 * 0.13).sin() * 0.5).collect(),
            (0..len).map(|i| (i as f32 * 0.29).cos() * 0.4).collect(),
        ]
    }

    fn identity(spec: &SpecChunk) -> Result<SpecChunk> {
        Ok(spec.clone())
    }

    fn assert_close(got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len());
        for (i, (a, b)) in got.iter().zip(want).enumerate() {
            assert!((a - b).abs() < 1e-5, "sample {i}: {a} vs {b}");
        }
    }

    #[test]
    fn starts_match_audio_separator_schedule() {
        // Values recorded in fixtures/golden/dsp/params.json.
        assert_eq!(chunk_starts(10600, 8192, 8192), [0, 2408]);
        assert_eq!(chunk_starts(10600, 8192, 2048), [0, 2048, 2408]);
        assert_eq!(chunk_starts(100, 128, 128), [0]);
        assert_eq!(chunk_starts(0, 128, 128), Vec::<usize>::new());
    }

    #[test]
    fn hamming_matches_scipy_definition() {
        let w = hamming_symmetric(5);
        let expected = [0.08, 0.54, 1.0, 0.54, 0.08];
        for (a, b) in w.iter().zip(expected) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn mono_is_rejected() {
        let [left, _] = stereo(256);
        let err = chunker(1, 1).run(&[&left], identity).unwrap_err();
        assert!(matches!(
            err,
            Error::ChannelCount {
                expected: 2,
                got: 1
            }
        ));
    }

    #[test]
    fn input_shorter_than_one_chunk_runs_one_short_chunk() {
        // 100 samples: one chunk of 13 frames whose iSTFT returns 96 samples; the last 4 stay zero.
        let [left, right] = stereo(100);
        let mut calls = Vec::new();
        let out = chunker(1, 1)
            .run(&[&left, &right], |spec| {
                calls.push(spec.shape());
                Ok(spec.clone())
            })
            .unwrap();
        assert_eq!(calls, [[1, 34, 13, 2]]);
        assert_close(&out[0][..96], &left[..96]);
        assert_close(&out[1][..96], &right[..96]);
        assert!(
            out.iter()
                .all(|c| c.len() == 100 && c[96..].iter().all(|&x| x == 0.0))
        );
    }

    #[test]
    fn exact_multiple_of_step_reconstructs_input() {
        // 512 samples, step 32: starts 0..=384 in steps of 32, the last one already ends at the input end.
        let [left, right] = stereo(512);
        let mut chunker = chunker(4, 3);
        assert_eq!(
            chunk_starts(512, chunker.chunk_size(), chunker.step()),
            (0..=384).step_by(32).collect::<Vec<_>>()
        );
        let mut batches = Vec::new();
        let out = chunker
            .run(&[&left, &right], |spec| {
                batches.push(spec.batch());
                Ok(spec.clone())
            })
            .unwrap();
        assert_eq!(batches, [3, 3, 3, 3, 1]);
        assert_close(&out[0], &left);
        assert_close(&out[1], &right);
    }

    #[test]
    fn network_shape_change_is_an_error() {
        let [left, right] = stereo(256);
        let err = chunker(1, 1)
            .run(&[&left, &right], |spec| {
                Ok(SpecChunk::zeros(
                    spec.batch(),
                    spec.rows(),
                    spec.frames() - 1,
                ))
            })
            .unwrap_err();
        assert!(matches!(err, Error::SpecShape { .. }));
    }

    #[test]
    fn network_error_propagates() {
        let [left, right] = stereo(256);
        let err = chunker(1, 1)
            .run(&[&left, &right], |_| {
                Err(Error::Network("model failed".into()))
            })
            .unwrap_err();
        assert!(matches!(err, Error::Network(_)));
    }
}
