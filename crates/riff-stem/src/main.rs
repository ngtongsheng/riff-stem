use std::io::IsTerminal;
use std::process::ExitCode;

use riff_stem::{Io, RealBackend, run};

fn main() -> ExitCode {
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let io = Io {
        stdin: &mut std::io::stdin().lock(),
        stdout_tty: stdout.is_terminal(),
        stderr_tty: stderr.is_terminal(),
        stdout: &mut stdout.lock(),
        stderr: &mut stderr.lock(),
    };
    ExitCode::from(run(std::env::args_os(), io, &RealBackend))
}
