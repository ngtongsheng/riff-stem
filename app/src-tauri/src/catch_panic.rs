//! A panic in a library costs the song or the download it came from, not the thread that others wait for.

use std::panic::{self, AssertUnwindSafe};

/// What `work` returns; a panic in it as a text. The caller drops whatever the panic may have left half done.
pub fn catch_panic<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(work)).map_err(|panic| {
        let message = panic
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| panic.downcast_ref::<String>().map(String::as_str));
        format!("internal error: {}", message.unwrap_or("no message"))
    })
}
