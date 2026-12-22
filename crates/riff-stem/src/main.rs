use std::io::IsTerminal;
use std::process::ExitCode;

use riff_stem::{Io, RealBackend, run};

fn main() -> ExitCode {
    // Unlocked handles: the prompts read and write the same streams, and the stdin lock is not reentrant.
    let mut stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let io = Io {
        stdin_tty: stdin.is_terminal(),
        stdin: &mut stdin,
        stdout_tty: stdout.is_terminal(),
        stdout: &mut stdout,
        stderr_tty: stderr.is_terminal(),
        stderr: &mut stderr,
    };
    ExitCode::from(run(std::env::args_os(), io, &RealBackend))
}
