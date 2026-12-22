//! Per-arch maths around the chunk loop, mirroring audio-separator 0.49.1 (D6): peak normalisation, padding,
//! the residual stem and the MDX-Net gains.

use riff_stem_dsp::{ChunkPlan, ChunkScheme, Mdx, Roformer, Stft, hann_periodic};
use riff_stem_runtime::ChunkParams;

use crate::audio::Pcm;
use crate::{Error, Result};

/// `spec_utils.normalize` ceiling: louder audio is scaled down to it, quieter audio is left alone.
const PEAK: f32 = 0.9;

pub(crate) enum Scheme {
    /// `MDXCSeparator`: input shorter than one chunk is zero-padded to a full chunk (L1 #06).
    Roformer(ChunkScheme),
    /// `MDXSeparator`: the first stem is scaled by the input's original peak and the residual subtracts it times
    /// `compensate`.
    Mdx {
        chunks: ChunkScheme,
        compensate: f32,
    },
}

fn to_usize(value: u32) -> usize {
    value as usize
}

impl Scheme {
    pub(crate) fn new(params: &ChunkParams) -> Result<Self> {
        Ok(match params {
            ChunkParams::Roformer(p) => {
                let n_fft = to_usize(p.n_fft);
                let stft = Stft::new(n_fft, to_usize(p.hop), hann_periodic(n_fft))?;
                Self::Roformer(
                    Roformer::new(stft, to_usize(p.dim_t), to_usize(p.num_overlap))?.into(),
                )
            }
            ChunkParams::Mdx(p) => Self::Mdx {
                chunks: Mdx::new(
                    to_usize(p.n_fft),
                    to_usize(p.hop),
                    to_usize(p.dim_f),
                    to_usize(p.dim_t),
                    p.overlap,
                )?
                .into(),
                // numpy keeps float32 maths when a Python float multiplies a float32 array.
                compensate: p.compensate as f32,
            },
            ChunkParams::Vr(_) => {
                return Err(Error::Input("VR models are not supported yet".to_owned()));
            }
        })
    }

    /// The model's stem and the residual, each peak-normalised. `demix` runs the chunk loop.
    pub(crate) fn split(
        &self,
        input: &Pcm,
        demix: impl FnOnce(&ChunkPlan, &[&[f32]]) -> Result<Vec<Vec<f32>>>,
    ) -> Result<[Pcm; 2]> {
        let len = input.frames();
        let mut mix = input.clone();
        normalise(&mut mix);
        let (first, compensate) = match self {
            Self::Roformer(chunks) => {
                let size = chunks.chunk_size();
                let padded = (len < size).then(|| {
                    mix.channels.clone().map(|mut c| {
                        c.resize(size, 0.0);
                        c
                    })
                });
                let channels = padded.as_ref().unwrap_or(&mix.channels);
                let audio = [channels[0].as_slice(), channels[1].as_slice()];
                let out = demix(&chunks.plan(audio[0].len()), &audio)?;
                (stereo(out, len, 1.0), 1.0)
            }
            Self::Mdx { chunks, compensate } => {
                let audio = [mix.channels[0].as_slice(), mix.channels[1].as_slice()];
                let out = demix(&chunks.plan(len), &audio)?;
                (stereo(out, len, peak(input)), *compensate)
            }
        };
        let mut second = Pcm {
            channels: [0, 1].map(|c| {
                mix.channels[c]
                    .iter()
                    .zip(&first.channels[c])
                    .map(|(m, v)| m - v * compensate)
                    .collect()
            }),
        };
        let mut first = first;
        normalise(&mut first);
        normalise(&mut second);
        Ok([first, second])
    }
}

/// The first `len` samples of each channel, times `gain`.
fn stereo(out: Vec<Vec<f32>>, len: usize, gain: f32) -> Pcm {
    let mut channels = out.into_iter().map(|mut c| {
        c.truncate(len);
        c.iter_mut().for_each(|x| *x *= gain);
        c
    });
    Pcm {
        channels: [0, 1].map(|_| channels.next().expect("schemes return stereo")),
    }
}

fn peak(pcm: &Pcm) -> f32 {
    pcm.channels
        .iter()
        .flatten()
        .fold(0.0, |m, x| m.max(x.abs()))
}

fn normalise(pcm: &mut Pcm) {
    let peak = peak(pcm);
    if peak > PEAK {
        let gain = PEAK / peak;
        pcm.channels.iter_mut().flatten().for_each(|x| *x *= gain);
    }
}
