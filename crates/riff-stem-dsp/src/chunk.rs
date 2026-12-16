//! Chunk schemes as separate stages (plan, analyse a batch, synthesise a batch, finish) so STFT, network and
//! iSTFT can run on different threads, plus the Roformer scheme, ported from audio-separator 0.49.1
//! (`MDXCSeparator.demix` Roformer branch and `_roformer_chunk_starts` in `mdxc_separator.py`).

use std::f64::consts::PI;
use std::ops::Range;

use crate::mdx::Mdx;
use crate::stft::{Stft, equal_len};
use crate::{Error, Result};

/// Channels every scheme expects (planar stereo).
pub const CHANNELS: usize = 2;

/// Spectrograms for a batch of chunks, row-major with a scheme-specific 4-D shape (the ONNX graph IO):
/// Roformer `[batch, freq * 2 + channel, frame, 2]`, MDX-Net `[batch, channel * 2 + part, freq, frame]`.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecChunk {
    shape: [usize; 4],
    data: Vec<f32>,
}

impl SpecChunk {
    pub fn zeros(shape: [usize; 4]) -> Self {
        Self {
            shape,
            data: vec![0.0; shape.iter().product()],
        }
    }

    pub fn from_vec(shape: [usize; 4], data: Vec<f32>) -> Result<Self> {
        let expected = shape.iter().product();
        if data.len() != expected {
            return Err(Error::BufferLength {
                expected,
                got: data.len(),
            });
        }
        Ok(Self { shape, data })
    }

    pub fn shape(&self) -> [usize; 4] {
        self.shape
    }

    pub fn batch(&self) -> usize {
        self.shape[0]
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

    /// One batch item, shape `shape()[1..]`.
    pub fn item(&self, index: usize) -> &[f32] {
        let size = self.item_size();
        &self.data[index * size..(index + 1) * size]
    }

    pub fn item_mut(&mut self, index: usize) -> &mut [f32] {
        let size = self.item_size();
        &mut self.data[index * size..(index + 1) * size]
    }

    fn item_size(&self) -> usize {
        self.shape[1..].iter().product()
    }
}

/// Weighted sums of the synthesised chunks and of their weights, one sample per scheme buffer position.
pub(crate) struct Overlap {
    pub(crate) result: Vec<Vec<f32>>,
    pub(crate) counter: Vec<f32>,
}

impl Overlap {
    fn new(len: usize) -> Self {
        Self {
            result: vec![vec![0.0; len]; CHANNELS],
            counter: vec![0.0; len],
        }
    }
}

/// What a scheme does per chunk; `len` is always the input length the plan was made for.
pub(crate) trait Scheme {
    fn chunk_size(&self) -> usize;
    fn starts(&self, len: usize) -> Vec<usize>;
    /// Shape of one batch item.
    fn item_shape(&self, len: usize) -> [usize; 3];
    /// Length of the overlap-add buffer.
    fn buffer_len(&self, len: usize) -> usize;
    fn analyse(
        &mut self,
        audio: &[&[f32]],
        len: usize,
        start: usize,
        out: &mut [f32],
    ) -> Result<()>;
    fn synthesise(
        &mut self,
        len: usize,
        start: usize,
        item: &[f32],
        acc: &mut Overlap,
    ) -> Result<()>;
    fn finish(&self, len: usize, acc: Overlap) -> Vec<Vec<f32>>;
}

/// A chunk scheme with its parameters. Cloning is cheap (FFT plans are shared); each stage owns a clone.
#[derive(Clone)]
pub enum ChunkScheme {
    Roformer(Roformer),
    Mdx(Mdx),
}

impl From<Roformer> for ChunkScheme {
    fn from(scheme: Roformer) -> Self {
        Self::Roformer(scheme)
    }
}

impl From<Mdx> for ChunkScheme {
    fn from(scheme: Mdx) -> Self {
        Self::Mdx(scheme)
    }
}

impl ChunkScheme {
    fn inner(&self) -> &dyn Scheme {
        match self {
            Self::Roformer(s) => s,
            Self::Mdx(s) => s,
        }
    }

    fn inner_mut(&mut self) -> &mut dyn Scheme {
        match self {
            Self::Roformer(s) => s,
            Self::Mdx(s) => s,
        }
    }

    /// Samples one chunk spans.
    pub fn chunk_size(&self) -> usize {
        self.inner().chunk_size()
    }

    /// Chunk schedule for an input of `len` samples per channel.
    pub fn plan(&self, len: usize) -> ChunkPlan {
        ChunkPlan {
            starts: self.inner().starts(len),
            scheme: self.clone(),
            len,
        }
    }
}

/// The chunks of one input. Batches are index ranges into the chunk list; any split works, so a caller can
/// shrink the batch size mid-run.
#[derive(Clone)]
pub struct ChunkPlan {
    scheme: ChunkScheme,
    len: usize,
    starts: Vec<usize>,
}

impl ChunkPlan {
    pub fn input_len(&self) -> usize {
        self.len
    }

    pub fn chunk_count(&self) -> usize {
        self.starts.len()
    }

    /// Tensor shape of a batch of `batch` chunks.
    pub fn batch_shape(&self, batch: usize) -> [usize; 4] {
        let [a, b, c] = self.scheme.inner().item_shape(self.len);
        [batch, a, b, c]
    }

    /// STFT stage; owns its own FFT state, so it can live on another thread.
    pub fn analyser(&self) -> Analyser {
        Analyser { plan: self.clone() }
    }

    /// iSTFT and overlap-add stage; owns its own FFT state and the output buffers.
    pub fn synthesiser(&self) -> Synthesiser {
        Synthesiser {
            overlap: Overlap::new(self.scheme.inner().buffer_len(self.len)),
            plan: self.clone(),
        }
    }

    fn batch_starts(&self, chunks: Range<usize>) -> Result<&[usize]> {
        self.starts
            .get(chunks)
            .ok_or(Error::InvalidParameter("chunk range outside the plan"))
    }
}

pub struct Analyser {
    plan: ChunkPlan,
}

impl Analyser {
    /// Spectrograms of `chunks` of `audio` (planar, `CHANNELS` channels, the plan's length).
    pub fn analyse(&mut self, audio: &[&[f32]], chunks: Range<usize>) -> Result<SpecChunk> {
        let len = self.plan.len;
        let got = check_audio(audio)?;
        if got != len {
            return Err(Error::BufferLength { expected: len, got });
        }
        let shape = self.plan.batch_shape(chunks.len());
        let starts = self.plan.batch_starts(chunks)?.to_vec();
        let mut spec = SpecChunk::zeros(shape);
        let scheme = self.plan.scheme.inner_mut();
        for (index, start) in starts.into_iter().enumerate() {
            scheme.analyse(audio, len, start, spec.item_mut(index))?;
        }
        Ok(spec)
    }
}

pub struct Synthesiser {
    plan: ChunkPlan,
    overlap: Overlap,
}

impl Synthesiser {
    /// Adds the network output for `chunks`; `spec` must have the shape `analyse` gave for the same range.
    pub fn add(&mut self, chunks: Range<usize>, spec: &SpecChunk) -> Result<()> {
        let len = self.plan.len;
        let expected = self.plan.batch_shape(chunks.len());
        if spec.shape() != expected {
            return Err(Error::SpecShape {
                expected,
                got: spec.shape(),
            });
        }
        let starts = self.plan.batch_starts(chunks)?.to_vec();
        let scheme = self.plan.scheme.inner_mut();
        for (index, start) in starts.into_iter().enumerate() {
            scheme.synthesise(len, start, spec.item(index), &mut self.overlap)?;
        }
        Ok(())
    }

    /// Planar output, same length as the input.
    pub fn finish(self) -> Vec<Vec<f32>> {
        self.plan.scheme.inner().finish(self.plan.len, self.overlap)
    }
}

fn check_audio(audio: &[&[f32]]) -> Result<usize> {
    if audio.len() != CHANNELS {
        return Err(Error::ChannelCount {
            expected: CHANNELS,
            got: audio.len(),
        });
    }
    equal_len(audio)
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

/// Roformer scheme: overlap-add with symmetric Hamming weights divided by their sum. Input shorter than one
/// chunk runs as one short chunk; samples its iSTFT does not reach stay zero, as in the reference.
#[derive(Clone)]
pub struct Roformer {
    stft: Stft,
    chunk_size: usize,
    step: usize,
    weights: Vec<f32>,
    waves: Vec<Vec<f32>>,
}

impl Roformer {
    /// `frames_per_chunk` is the model's `inference.dim_t`; the chunk spans `hop * (frames_per_chunk - 1)` samples.
    pub fn new(stft: Stft, frames_per_chunk: usize, num_overlap: usize) -> Result<Self> {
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
        Ok(Self {
            stft,
            chunk_size,
            step: chunk_size / num_overlap,
            weights: hamming_symmetric(chunk_size),
            waves: vec![Vec::new(); CHANNELS],
        })
    }

    pub fn step(&self) -> usize {
        self.step
    }

    /// Every chunk is full length except when the whole input is shorter than one chunk (a single chunk).
    fn part_len(&self, len: usize) -> usize {
        self.chunk_size.min(len)
    }
}

impl Scheme for Roformer {
    fn chunk_size(&self) -> usize {
        self.chunk_size
    }

    fn starts(&self, len: usize) -> Vec<usize> {
        chunk_starts(len, self.chunk_size, self.step)
    }

    fn item_shape(&self, len: usize) -> [usize; 3] {
        let frames = self.stft.frames(self.part_len(len));
        [self.stft.freq_bins() * CHANNELS, frames, 2]
    }

    fn buffer_len(&self, len: usize) -> usize {
        len
    }

    fn analyse(
        &mut self,
        audio: &[&[f32]],
        len: usize,
        start: usize,
        out: &mut [f32],
    ) -> Result<()> {
        let part_len = self.part_len(len);
        let parts: Vec<&[f32]> = audio.iter().map(|c| &c[start..start + part_len]).collect();
        self.stft.forward(&parts, out)
    }

    fn synthesise(
        &mut self,
        len: usize,
        start: usize,
        item: &[f32],
        acc: &mut Overlap,
    ) -> Result<()> {
        let part_len = self.part_len(len);
        let frames = self.stft.frames(part_len);
        self.stft.inverse(item, frames, &mut self.waves)?;
        let safe_len = part_len.min(self.waves[0].len());
        let weights = &self.weights[..safe_len];
        for (result, wave) in acc.result.iter_mut().zip(&self.waves) {
            for ((r, x), w) in result[start..start + safe_len]
                .iter_mut()
                .zip(wave)
                .zip(weights)
            {
                *r += x * w;
            }
        }
        for (n, w) in acc.counter[start..start + safe_len].iter_mut().zip(weights) {
            *n += w;
        }
        Ok(())
    }

    fn finish(&self, _len: usize, mut acc: Overlap) -> Vec<Vec<f32>> {
        for channel in &mut acc.result {
            for (r, n) in channel.iter_mut().zip(&acc.counter) {
                *r /= n.max(1e-10);
            }
        }
        acc.result
    }
}

/// Runs every stage in sequence on the caller's thread: analyse a batch, call the network, synthesise it.
pub struct Chunker {
    scheme: ChunkScheme,
    batch_size: usize,
}

impl Chunker {
    /// Roformer chunker; see [`Roformer::new`].
    pub fn new(
        stft: Stft,
        frames_per_chunk: usize,
        num_overlap: usize,
        batch_size: usize,
    ) -> Result<Self> {
        Self::with_scheme(
            Roformer::new(stft, frames_per_chunk, num_overlap)?.into(),
            batch_size,
        )
    }

    pub fn with_scheme(scheme: ChunkScheme, batch_size: usize) -> Result<Self> {
        if batch_size == 0 {
            return Err(Error::InvalidParameter("batch_size must be at least 1"));
        }
        Ok(Self { scheme, batch_size })
    }

    pub fn chunk_size(&self) -> usize {
        self.scheme.chunk_size()
    }

    /// Runs `network` over every chunk of `audio` (planar, `CHANNELS` channels) and returns the overlap-added
    /// output, same length as the input.
    pub fn run<F>(&self, audio: &[&[f32]], mut network: F) -> Result<Vec<Vec<f32>>>
    where
        F: FnMut(&SpecChunk) -> Result<SpecChunk>,
    {
        let plan = self.scheme.plan(check_audio(audio)?);
        let mut analyser = plan.analyser();
        let mut synthesiser = plan.synthesiser();
        let count = plan.chunk_count();
        for first in (0..count).step_by(self.batch_size) {
            let chunks = first..(first + self.batch_size).min(count);
            let spec = analyser.analyse(audio, chunks.clone())?;
            synthesiser.add(chunks, &network(&spec)?)?;
        }
        Ok(synthesiser.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stft::hann_periodic;

    fn roformer(num_overlap: usize) -> Roformer {
        // n_fft 32, hop 8, 17 frames per chunk: chunk 128 samples.
        let stft = Stft::new(32, 8, hann_periodic(32)).unwrap();
        Roformer::new(stft, 17, num_overlap).unwrap()
    }

    fn chunker(num_overlap: usize, batch_size: usize) -> Chunker {
        Chunker::with_scheme(roformer(num_overlap).into(), batch_size).unwrap()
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
        let scheme = roformer(4);
        assert_eq!(
            chunk_starts(512, scheme.chunk_size, scheme.step()),
            (0..=384).step_by(32).collect::<Vec<_>>()
        );
        let mut batches = Vec::new();
        let out = chunker(4, 3)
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
                let [b, rows, frames, two] = spec.shape();
                Ok(SpecChunk::zeros([b, rows, frames - 1, two]))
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
    /// A network that is not the identity, so a chunk routed to the wrong place shows up in the output.
    fn scale_by_position(spec: &SpecChunk) -> SpecChunk {
        let mut out = spec.clone();
        for (i, x) in out.as_mut_slice().iter_mut().enumerate() {
            *x *= 0.5 + 0.25 * ((i % 7) as f32);
        }
        out
    }

    /// Analysis and synthesis on their own threads, the network on the caller's, as core runs them.
    fn run_staged(plan: &ChunkPlan, audio: &[&[f32]], batch_size: usize) -> Vec<Vec<f32>> {
        let count = plan.chunk_count();
        let batches: Vec<Range<usize>> = (0..count)
            .step_by(batch_size)
            .map(|first| first..(first + batch_size).min(count))
            .collect();
        let (spec_tx, spec_rx) = std::sync::mpsc::sync_channel(1);
        let (out_tx, out_rx) = std::sync::mpsc::sync_channel::<(Range<usize>, SpecChunk)>(1);
        std::thread::scope(|scope| {
            let mut analyser = plan.analyser();
            let to_analyse = batches.clone();
            scope.spawn(move || {
                for chunks in to_analyse {
                    let spec = analyser.analyse(audio, chunks.clone()).unwrap();
                    spec_tx.send((chunks, spec)).unwrap();
                }
            });
            let mut synthesiser = plan.synthesiser();
            let synthesis = scope.spawn(move || {
                for (chunks, spec) in out_rx {
                    synthesiser.add(chunks, &spec).unwrap();
                }
                synthesiser.finish()
            });
            for (chunks, spec) in spec_rx {
                out_tx.send((chunks, scale_by_position(&spec))).unwrap();
            }
            drop(out_tx);
            synthesis.join().unwrap()
        })
    }

    #[test]
    fn staged_matches_run_bit_for_bit() {
        for len in [100, 512, 700] {
            let [left, right] = stereo(len);
            let audio: [&[f32]; 2] = [&left, &right];
            let scheme: ChunkScheme = roformer(4).into();
            let plan = scheme.plan(len);
            for batch_size in [1, 3] {
                let run = Chunker::with_scheme(scheme.clone(), batch_size)
                    .unwrap()
                    .run(&audio, |spec| Ok(scale_by_position(spec)))
                    .unwrap();
                assert_eq!(
                    run_staged(&plan, &audio, batch_size),
                    run,
                    "len {len} batch {batch_size}"
                );
            }
        }
    }

    #[test]
    fn analyser_rejects_wrong_length_and_range() {
        let [left, right] = stereo(512);
        let plan = ChunkScheme::from(roformer(1)).plan(512);
        let mut analyser = plan.analyser();
        assert!(matches!(
            analyser.analyse(&[&left[..500], &right[..500]], 0..1),
            Err(Error::BufferLength {
                expected: 512,
                got: 500
            })
        ));
        assert!(matches!(
            analyser.analyse(&[&left, &right], 0..plan.chunk_count() + 1),
            Err(Error::InvalidParameter(_))
        ));
    }

    #[test]
    fn stages_are_send() {
        fn send<T: Send>() {}
        send::<ChunkPlan>();
        send::<Analyser>();
        send::<Synthesiser>();
        send::<SpecChunk>();
    }
}
