//! Stand-in for uv in tests (a bin target of this crate). Copy it into a cache as the managed uv; a `.mode` file named
//! like the copy (`uv.mode`) picks the behaviour. Every call's arguments are appended to `uv.args`. It writes to both
//! streams, as uv and PyTorch do.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let exe = std::env::current_exe().expect("own path");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(exe.with_extension("args"))
        .expect("args log");
    writeln!(log, "{}", args.join(" ")).expect("write args log");

    println!("CONVERTER NOISE on stdout");
    eprintln!("CONVERTER NOISE on stderr");
    let target = args
        .iter()
        .position(|arg| arg == "--target")
        .and_then(|flag| args.get(flag + 1))
        .expect("--target");
    fs::write(target, b"converted model").expect("write the target");

    let mode = fs::read_to_string(exe.with_extension("mode")).unwrap_or_default();
    if mode.trim() == "fail" {
        eprintln!("RuntimeError: unexpected key in state_dict");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
