//! Clearing the cache keeps out whatever reads or writes it, and the other way round (D6).

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheUse {
    /// From "Split" until the worker has let go of the model, which is later than the end of a cancelled run.
    Split,
    Download,
    Export,
    Removal,
}

impl CacheUse {
    fn refusal(self) -> &'static str {
        match self {
            Self::Split => "a split has not ended yet",
            Self::Download => "a model is still downloading",
            Self::Export => "an export has not ended yet",
            Self::Removal => "a model is being removed",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CacheGate(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    inner: Mutex<Inner>,
    /// Signalled when a clear ends.
    cleared: Condvar,
}

#[derive(Debug, Default)]
struct Inner {
    uses: Vec<CacheUse>,
    clearing: bool,
    closing: bool,
}

/// No clear starts before this is dropped.
#[derive(Debug)]
pub struct InUse {
    gate: CacheGate,
    what: CacheUse,
}

/// Ends the clear when dropped, so that a panic in it does not refuse everything from then on.
struct Clearing<'a>(&'a CacheGate);

impl CacheGate {
    /// Refused while the cache is being cleared.
    pub fn enter(&self, what: CacheUse) -> Result<InUse, String> {
        let mut inner = self.lock();
        if inner.clearing {
            return Err("The cache is being cleared. Try again when that is done".to_owned());
        }
        inner.uses.push(what);
        Ok(InUse {
            gate: self.clone(),
            what,
        })
    }

    /// Runs `clear` unless the cache is in use.
    pub fn clear<T>(&self, clear: impl FnOnce() -> T) -> Result<T, String> {
        let _clearing = self.start_clearing()?;
        Ok(clear())
    }

    fn start_clearing(&self) -> Result<Clearing<'_>, String> {
        let mut inner = self.lock();
        let refusal = if inner.closing {
            Some("the app is closing")
        } else if inner.clearing {
            Some("it is being cleared already")
        } else {
            inner.uses.first().map(|what| what.refusal())
        };
        if let Some(refusal) = refusal {
            return Err(format!("The cache cannot be cleared: {refusal}"));
        }
        inner.clearing = true;
        Ok(Clearing(self))
    }

    /// Lets no clear start any more, and waits up to `limit` for the one that is on.
    pub fn close(&self, limit: Duration) {
        let mut inner = self.lock();
        inner.closing = true;
        // Ended or not, the app exits after this.
        drop(
            self.0
                .cleared
                .wait_timeout_while(inner, limit, |inner| inner.clearing),
        );
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        let mut inner = self.gate.lock();
        if let Some(at) = inner.uses.iter().position(|what| *what == self.what) {
            inner.uses.swap_remove(at);
        }
    }
}

impl Drop for Clearing<'_> {
    fn drop(&mut self) {
        self.0.lock().clearing = false;
        self.0.0.cleared.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::thread;

    use super::*;

    const ALL: [CacheUse; 4] = [
        CacheUse::Split,
        CacheUse::Download,
        CacheUse::Export,
        CacheUse::Removal,
    ];

    #[test]
    fn a_clear_waits_for_no_use_and_is_refused_until_the_last_one_ends() {
        let gate = CacheGate::default();
        for what in ALL {
            let first = gate.enter(what).unwrap();
            let second = gate.enter(what).unwrap();
            drop(first);
            let refusal = gate.clear(|| panic!("the cache is in use")).unwrap_err();
            assert!(refusal.contains(what.refusal()), "{refusal}");
            drop(second);
            gate.clear(|| ()).unwrap();
        }
    }

    #[test]
    fn nothing_starts_during_a_clear() {
        let gate = CacheGate::default();
        gate.clear(|| {
            for what in ALL {
                assert!(gate.enter(what).is_err(), "{what:?}");
            }
            assert!(gate.clear(|| ()).is_err());
        })
        .unwrap();
        for what in ALL {
            gate.enter(what).unwrap();
        }
    }

    #[test]
    fn closing_the_app_waits_for_a_clear_and_lets_no_other_start() {
        let gate = CacheGate::default();
        let ended = AtomicBool::new(false);
        let (started, start) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(|| {
                gate.clear(|| {
                    started.send(()).unwrap();
                    while !gate.lock().closing {
                        thread::yield_now();
                    }
                    ended.store(true, Ordering::SeqCst);
                })
                .unwrap();
            });
            start.recv_timeout(Duration::from_secs(20)).unwrap();
            gate.close(Duration::from_secs(20));
            assert!(ended.load(Ordering::SeqCst));
        });
        assert!(gate.clear(|| ()).is_err());
    }
}
