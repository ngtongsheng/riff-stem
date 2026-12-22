//! The chunk loop as three stages (P15): STFT of batch N+1 and iSTFT of batch N-1 run on their own threads while
//! the model runs batch N on the caller's thread. A batch that runs out of memory is split in halves (D8).

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use ndarray::ArrayView4;
use riff_stem_dsp::{ChunkPlan, SpecChunk};
use riff_stem_runtime::{EngineError, Loaded};

use crate::{CancellationToken, Error, Result};

/// The model call: one batch of spectrograms in, the same shape out. A VR model takes magnitudes
/// `[batch, channel, row, window]` and returns a mask with a shorter last axis: `window` minus the context it drops on
/// both sides (128 frames each for v5, 64 for v5.1). [`Loaded`] implements it; tests and other
/// backends can bring their own. Return [`EngineError::OutOfMemory`] to have the batch split and retried.
pub trait Network {
    fn run(&mut self, batch: &SpecChunk) -> std::result::Result<SpecChunk, EngineError>;
}

impl Network for Loaded {
    fn run(&mut self, batch: &SpecChunk) -> std::result::Result<SpecChunk, EngineError> {
        let view = ArrayView4::from_shape(batch.shape(), batch.as_slice())
            .expect("a SpecChunk's buffer always matches its shape");
        let out = self.engine.run(view)?;
        let (b, rows, frames, last) = out.dim();
        let data = if out.is_standard_layout() {
            out.into_raw_vec_and_offset().0
        } else {
            out.iter().copied().collect()
        };
        Ok(SpecChunk::from_vec([b, rows, frames, last], data)
            .expect("an Array4's element count matches its shape"))
    }
}

/// What the model stage needs besides its channels.
pub(crate) struct ModelStage<'a> {
    pub network: &'a mut dyn Network,
    /// Chunks per batch; halved on out-of-memory and kept so later inputs start at the smaller size.
    pub batch: &'a mut usize,
    pub progress: &'a mut dyn FnMut(f64),
    pub cancel: &'a CancellationToken,
}

type Batch = (Range<usize>, SpecChunk);

/// Runs every chunk of `plan` over `audio` and returns the overlap-added output, equal to
/// `Chunker::run` with the same network. Progress is reported after each batch but the last.
pub(crate) fn demix(
    plan: &ChunkPlan,
    audio: &[&[f32]],
    mut stage: ModelStage,
) -> Result<Vec<Vec<f32>>> {
    let count = plan.chunk_count();
    let size = AtomicUsize::new((*stage.batch).max(1));
    let (spec_tx, spec_rx) = sync_channel::<riff_stem_dsp::Result<Batch>>(1);
    let (out_tx, out_rx) = sync_channel::<Batch>(1);
    let result = thread::scope(|scope| {
        let mut analyser = plan.analyser();
        let size = &size;
        scope.spawn(move || {
            let mut first = 0;
            while first < count {
                let end = (first + size.load(Ordering::Relaxed)).min(count);
                let batch = analyser
                    .analyse(audio, first..end)
                    .map(|spec| (first..end, spec));
                let failed = batch.is_err();
                if spec_tx.send(batch).is_err() || failed {
                    return;
                }
                first = end;
            }
        });
        let mut synthesiser = plan.synthesiser();
        let synthesis = scope.spawn(move || -> riff_stem_dsp::Result<Vec<Vec<f32>>> {
            for (chunks, spec) in out_rx {
                synthesiser.add(chunks, &spec)?;
            }
            Ok(synthesiser.finish())
        });
        // Returning drops both channel ends it owns, which stops the other stages.
        let modelled = run_model(spec_rx, out_tx, count, size, &mut stage);
        let synthesised = synthesis
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        modelled?;
        Ok(synthesised?)
    });
    *stage.batch = size.into_inner();
    result
}

fn run_model(
    specs: Receiver<riff_stem_dsp::Result<Batch>>,
    out: SyncSender<Batch>,
    count: usize,
    size: &AtomicUsize,
    stage: &mut ModelStage,
) -> Result<()> {
    let mut done = 0;
    for batch in specs {
        let (chunks, spec) = batch?;
        // Batches analysed before a split arrive at the old size and are cut down in the loop.
        let mut queue = VecDeque::from([(chunks, spec)]);
        while let Some((chunks, spec)) = queue.pop_front() {
            if stage.cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let size_now = size.load(Ordering::Relaxed);
            if spec.batch() > size_now {
                // Queued before a split: later batches use the smaller size (D8).
                for piece in split(chunks, spec, size_now)?.into_iter().rev() {
                    queue.push_front(piece);
                }
                continue;
            }
            match stage.network.run(&spec) {
                Ok(output) => {
                    done += chunks.len();
                    if out.send((chunks, output)).is_err() {
                        // The synthesiser failed; its error is the one returned.
                        return Ok(());
                    }
                    if done < count {
                        (stage.progress)(done as f64 / count as f64);
                    }
                }
                Err(EngineError::OutOfMemory { message }) => {
                    let half = halved(spec.batch(), message)?;
                    size.store(half, Ordering::Relaxed);
                    for piece in split(chunks, spec, half)?.into_iter().rev() {
                        queue.push_front(piece);
                    }
                }
                Err(error) => return Err(Error::Model(error)),
            }
        }
    }
    Ok(())
}

/// The size to retry with after `batch` chunks ran out of memory; an error when one chunk already did (D8).
pub(crate) fn halved(batch: usize, message: String) -> Result<usize> {
    if batch <= 1 {
        return Err(Error::OutOfMemory(message));
    }
    Ok(batch.div_ceil(2))
}

/// `spec` cut into batches of at most `size` chunks, in order.
fn split(chunks: Range<usize>, spec: SpecChunk, size: usize) -> Result<Vec<Batch>> {
    if spec.batch() <= size {
        return Ok(vec![(chunks, spec)]);
    }
    let [_, a, b, c] = spec.shape();
    let item = a * b * c;
    let start = chunks.start;
    chunks
        .clone()
        .step_by(size)
        .map(|first| {
            let end = (first + size).min(chunks.end);
            let data = spec.as_slice()[(first - start) * item..(end - start) * item].to_vec();
            Ok((
                first..end,
                SpecChunk::from_vec([end - first, a, b, c], data)?,
            ))
        })
        .collect()
}
