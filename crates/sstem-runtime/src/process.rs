//! Child processes. Every spawn goes through here, so a caller without a console, such as a GUI app, sees no console
//! windows.

use std::ffi::OsStr;
use std::process::Command;

/// A [`Command`] for `program` that opens no console window on Windows. The child also gets no Ctrl+C from the
/// caller's console.
pub fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let command = Command::new(program);
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    command
}
