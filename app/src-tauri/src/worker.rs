//! The one thread that splits. It owns the loaded model: kept between the songs of a run, freed when the run ends.

use std::{io, thread};

use sstem_batch::{Backend, Batch, Event, Input};
use sstem_core::Options;
use sstem_runtime::Cache;

use crate::catch_panic::catch_panic;
use crate::gpu::MemoryLimited;
use crate::model_download::fetch_progress;
use crate::placement::place;
use crate::queue::{Job, Queue, Run};
use crate::song_source::Source;
use crate::state::{SongState, Stems};

/// Splits the queue's runs until the app closes. `backend` makes one per run.
pub fn start<B: Backend>(
    queue: Queue,
    cache: Cache,
    backend: impl Fn() -> B + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("split".to_owned())
        .spawn(move || {
            while let Some(run) = queue.next_run() {
                split_run(&queue, &run, &cache, &backend);
            }
            queue.worker_stopped();
        })?;
    Ok(())
}

fn split_run<B: Backend>(queue: &Queue, run: &Run, cache: &Cache, backend: &impl Fn() -> B) {
    let new_batch = || {
        Batch::new(
            MemoryLimited {
                backend: backend(),
                limit_gb: run.split.max_memory_gb,
            },
            sstem_batch::Run {
                options: Options {
                    cache: Some(cache.clone()),
                    ..run.split.options()
                },
                sample: run.split.sample,
                ..Default::default()
            },
        )
    };
    let mut batch = new_batch();
    while let Some(job) = queue.next_song(run) {
        let state =
            catch_panic(|| split_song(queue, run, &mut batch, &job)).unwrap_or_else(|reason| {
                // The next song loads the model again rather than use what the panic left.
                batch = new_batch();
                SongState::Failed { reason }
            });
        queue.finish(&job, state);
    }
}

/// Runs `job` to its last state, reporting the ones before it.
fn split_song<B: Backend>(queue: &Queue, run: &Run, batch: &mut Batch<B>, job: &Job) -> SongState {
    let input = match &job.source {
        Source::File(path) => Input::File(path),
        Source::Link(link) => Input::Url(link),
    };
    let result = batch.separate(
        input,
        |track| {
            // A link's audio is here now.
            queue.update(job, SongState::Splitting { progress: 0.0 });
            let title = track.source.map_or(&job.name, |source| &source.title);
            place(&run.save_to, title, track.sha256, run.split.sample)
        },
        &job.cancel,
        &mut |event| report(queue, job, event),
    );
    match result {
        Ok(done) => SongState::Done(Stems {
            model: batch.model_id().to_owned(),
            folder: done
                .sidecar
                .parent()
                .map_or_else(String::new, |folder| folder.display().to_string()),
            stems: done.stems.into_iter().map(|stem| stem.name).collect(),
        }),
        Err(error) => SongState::Failed {
            reason: error.message,
        },
    }
}

fn report(queue: &Queue, job: &Job, event: Event) {
    use sstem_runtime::Event as Runtime;
    let state = match event {
        Event::Source(source) => {
            queue.rename(job, source.title);
            SongState::Downloading { progress: None }
        }
        Event::Progress { fraction, .. } => SongState::Splitting { progress: fraction },
        // Another process holds the device.
        Event::Runtime(Runtime::Queued { .. }) => SongState::Ready,
        Event::Runtime(Runtime::Fallback { reason, .. }) => {
            return queue.fell_back_to_cpu(job, reason);
        }
        Event::Runtime(fetch) => SongState::Downloading {
            progress: fetch_progress(&fetch).flatten(),
        },
    };
    queue.update(job, state);
}
