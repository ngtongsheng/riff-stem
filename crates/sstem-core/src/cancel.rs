use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Asks a running separation to stop (D10). Clones share one flag, so any clone can cancel from another thread.
/// Checked before the model loads, after it loads and between batches; a cancelled run fails with
/// [`ErrorKind::Cancelled`](crate::ErrorKind::Cancelled) and writes no output.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
