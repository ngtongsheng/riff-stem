//! Stand-in for yt-dlp in tests (a bin target of this crate). Copy it next to a `.mode` file named like the copy (`yt-dlp.mode`); the mode picks
//! the behaviour. Every call's arguments are appended to `yt-dlp.args`.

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

    let mode = fs::read_to_string(exe.with_extension("mode")).unwrap_or_default();
    let metadata = args.iter().any(|a| a == "--print");
    match (mode.trim(), metadata) {
        ("unsupported", _) => fail("ERROR: [generic] Unsupported URL: nope"),
        ("extractor", _) => fail("ERROR: [youtube] abc: Unable to extract nsig function"),
        ("403", _) => fail("ERROR: unable to download video data: HTTP Error 403: Forbidden"),
        ("stream-403", false) => {
            fail("ERROR: unable to download video data: HTTP Error 403: Forbidden")
        }
        (_, true) => {
            println!("12.5 Fake Title");
            ExitCode::SUCCESS
        }
        ("cut", false) => {
            std::io::stdout()
                .write_all(&audio()[..1000])
                .expect("stdout");
            fail("ERROR: connection reset")
        }
        _ => {
            std::io::stdout().write_all(&audio()).expect("stdout");
            ExitCode::SUCCESS
        }
    }
}

/// Longer than the runtime's first read, so the stream is read in more than one piece.
fn audio() -> Vec<u8> {
    (0..40_000u32).map(|i| (i % 251) as u8).collect()
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}
