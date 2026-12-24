//! Exports take turns, and closing the app waits for the file being written.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use sstem_core::CancellationToken;

use crate::cache_use::InUse;

#[derive(Clone, Default)]
pub struct ExportTurns(Arc<Shared>);

#[derive(Default)]
struct Shared {
    /// Held by the export that is saving: two would write the same `.part` file.
    turn: Mutex<()>,
    closing: CancellationToken,
}

impl ExportTurns {
    /// Runs `save` once no other export is saving. It is to start no file after the token it gets is cancelled.
    /// The cache stays as it is meanwhile: an M4A needs the ffmpeg in it.
    pub fn take<T>(&self, _in_use: &InUse, save: impl FnOnce(&CancellationToken) -> T) -> T {
        let _turn = self.turn();
        save(&self.0.closing)
    }

    /// Lets no export start another file, and waits up to `limit` for the one being written.
    pub fn close(&self, limit: Duration) {
        self.0.closing.cancel();
        let (ended, end) = mpsc::channel();
        let turns = self.clone();
        // A lock has no wait with a limit, so another thread waits for it.
        thread::spawn(move || {
            drop(turns.turn());
            // Fails only past the limit.
            let _ = ended.send(());
        });
        // Ended or not, the app exits after this.
        let _ = end.recv_timeout(limit);
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.0.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
