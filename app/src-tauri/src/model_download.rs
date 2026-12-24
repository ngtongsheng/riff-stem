//! Fetching models for the dialog, in the background and one at a time, and the worker's backend, which takes turns
//! with those downloads: the runtime writes its partial files with no lock of its own.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::{io, thread};

use serde::Serialize;
use sstem_batch::{Backend, RealBackend, UrlSource};
use sstem_core::{DeviceRequest, Options, Separator};
use sstem_runtime::{Cache, Device, Event, Registry, models, ort_lib};

use crate::cache_use::InUse;
use crate::catalog;
use crate::catch_panic::catch_panic;

/// What the window hears about a download it asked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Download {
    pub id: String,
    #[serde(flatten)]
    pub state: DownloadState,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DownloadState {
    /// The fraction of the current part (model, runtime, ffmpeg); `None` when unknown.
    Downloading {
        progress: Option<f64>,
    },
    Done,
    Failed {
        reason: String,
    },
}

#[derive(Clone, Default)]
pub struct Downloads(Arc<Shared>);

#[derive(Default)]
struct Shared {
    /// Held by whoever is fetching.
    turn: Mutex<()>,
    /// Ids asked for whose download has not ended.
    pending: Mutex<HashSet<String>>,
}

impl Downloads {
    pub fn is_pending(&self, id: &str) -> bool {
        self.pending().contains(id)
    }

    /// Runs `fetch` for model `id` on its own thread once it is its turn. Asking again while it is pending does
    /// nothing.
    pub fn start(
        &self,
        id: String,
        in_use: InUse,
        fetch: impl FnOnce(&mut dyn FnMut(Event)) -> Result<(), String> + Send + 'static,
        report: impl Fn(Download) + Send + 'static,
    ) -> io::Result<()> {
        if !self.pending().insert(id.clone()) {
            return Ok(());
        }
        let downloads = self.clone();
        let pending_id = id.clone();
        let spawned = thread::Builder::new()
            .name("download".to_owned())
            .spawn(move || {
                let send = |state| {
                    report(Download {
                        id: id.clone(),
                        state,
                    });
                };
                send(DownloadState::Downloading { progress: None });
                let result = catch_panic(|| {
                    let _turn = downloads.turn(|| {});
                    fetch(&mut |event| {
                        if let Some(progress) = fetch_progress(&event) {
                            send(DownloadState::Downloading { progress });
                        }
                    })
                })
                .flatten();
                // Before the last report, so that the window can act on the model or the cache at once.
                downloads.pending().remove(&id);
                drop(in_use);
                send(match result {
                    Ok(()) => DownloadState::Done,
                    Err(reason) => DownloadState::Failed { reason },
                });
            });
        if spawned.is_err() {
            self.pending().remove(&pending_id);
        }
        spawned.map(drop)
    }

    /// Waits until nothing else is fetching. `waiting` is called first when something is.
    pub fn turn(&self, waiting: impl FnOnce()) -> MutexGuard<'_, ()> {
        match self.0.turn.try_lock() {
            Ok(turn) => turn,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                waiting();
                self.0.turn.lock().unwrap_or_else(PoisonError::into_inner)
            }
        }
    }

    fn pending(&self) -> MutexGuard<'_, HashSet<String>> {
        self.0
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// The fraction fetched, `None` inside while unknown. `None` for events that say nothing about progress.
pub fn fetch_progress(event: &Event) -> Option<Option<f64>> {
    match event {
        Event::Download { done, total, .. } => {
            Some((*total > 0).then(|| *done as f64 / *total as f64))
        }
        Event::Convert { .. } => Some(None),
        Event::Queued { .. } | Event::Fallback { .. } => None,
    }
}

/// The real backend, waiting for a download when loading would fetch something too.
pub struct AppBackend(pub Downloads);

impl Backend for AppBackend {
    fn load(
        &self,
        options: &Options,
        events: &mut dyn FnMut(Event),
    ) -> sstem_core::Result<Separator> {
        let _turn = (!is_cached(options)).then(|| {
            self.0.turn(|| {
                // Shows the song as downloading while it waits.
                events(Event::Download {
                    what: options.model.clone(),
                    done: 0,
                    total: 0,
                });
            })
        });
        RealBackend.load(options, events)
    }

    fn url_source(
        &self,
        yt_dlp: Option<&Path>,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(Event),
    ) -> sstem_runtime::Result<Box<dyn UrlSource>> {
        RealBackend.url_source(yt_dlp, cache, events)
    }
}

/// Whether loading has nothing to fetch. `false` when that cannot be told; the load then says why.
fn is_cached(options: &Options) -> bool {
    let (Some(cache), Ok(registry)) = (&options.cache, Registry::embedded()) else {
        return false;
    };
    let Ok(model) = registry.find(&options.model) else {
        return false;
    };
    let device = match options.device {
        DeviceRequest::Auto => catalog::machine_device(cache),
        DeviceRequest::Forced(device) => device,
    };
    let set = if device == Device::Cuda {
        ort_lib::OrtSet::Cuda
    } else {
        ort_lib::OrtSet::Base
    };
    let precision = catalog::precision_for(model, device, options.precision);
    models::path(cache, &registry, &model.id, precision).is_some()
        && ort_lib::missing(cache, set).is_empty()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;
    use crate::cache_use::{CacheGate, CacheUse};

    const PATIENCE: Duration = Duration::from_secs(20);

    #[test]
    fn a_download_reports_progress_and_its_end_once_per_model() {
        let downloads = Downloads::default();
        let gate = CacheGate::default();
        let in_use = || gate.enter(CacheUse::Download).unwrap();
        let (report, reports) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let to_window = report.clone();
        downloads
            .start(
                "a".to_owned(),
                in_use(),
                move |events| {
                    released.recv_timeout(PATIENCE).unwrap();
                    events(Event::Download {
                        what: "a".to_owned(),
                        done: 1,
                        total: 4,
                    });
                    Err("offline".to_owned())
                },
                move |download| to_window.send(download).unwrap(),
            )
            .unwrap();
        assert!(downloads.is_pending("a"));
        downloads
            .start(
                "a".to_owned(),
                in_use(),
                |_| panic!("a pending model is not fetched twice"),
                |_| panic!("a dropped request reports nothing"),
            )
            .unwrap();
        assert!(gate.clear(|| ()).is_err());
        release.send(()).unwrap();

        let next = || reports.recv_timeout(PATIENCE).unwrap().state;
        assert_eq!(next(), DownloadState::Downloading { progress: None });
        assert_eq!(
            next(),
            DownloadState::Downloading {
                progress: Some(0.25)
            }
        );
        assert_eq!(
            next(),
            DownloadState::Failed {
                reason: "offline".to_owned()
            }
        );
        assert!(!downloads.is_pending("a"));
        gate.clear(|| ()).unwrap();
    }
}
