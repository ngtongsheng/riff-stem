/// Progress and notices the runtime reports through an `&mut dyn FnMut(Event)` callback (D13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Download {
        what: String,
        done: u64,
        total: u64,
    },
    /// A downloaded model is being converted for the engine: once with `done` false, once with true.
    Convert {
        what: String,
        done: bool,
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
