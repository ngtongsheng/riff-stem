/// Progress and notices the runtime reports through an `&mut dyn FnMut(Event)` callback (D13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Download {
        what: String,
        done: u64,
        total: u64,
    },
    Queued {
        position: usize,
    },
    Fallback {
        from: String,
        to: String,
        reason: String,
    },
}
