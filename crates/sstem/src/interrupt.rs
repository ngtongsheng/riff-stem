//! Ctrl+C for a separation run: the first one cancels, the second exits at once.

use sstem_core::CancellationToken;

use crate::contract::ErrorKind;
use crate::exit;

pub(crate) fn cancel_on_ctrl_c(cancel: CancellationToken) {
    // Fails only when the process already has a handler; Ctrl+C then keeps doing what that one does.
    let _ = ctrlc::set_handler(move || {
        if cancel.is_cancelled() {
            std::process::exit(exit::code(ErrorKind::Cancelled).into());
        }
        cancel.cancel();
    });
}
