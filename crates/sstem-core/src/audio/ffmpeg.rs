//! ffmpeg fallback for formats symphonia cannot read. The runtime decides which ffmpeg runs (P8).

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use sstem_runtime::hidden_command;

use super::{Pcm, SAMPLE_RATE};
use crate::{Error, Result};

pub(super) fn decode_path(program: &Path, path: &Path, what: &str, reason: &str) -> Result<Pcm> {
    let mut command = command(program, &path.to_string_lossy());
    command.stdin(Stdio::null());
    run(command, None, what, reason)
}

pub(super) fn decode_bytes(program: &Path, bytes: &[u8], reason: &str) -> Result<Pcm> {
    run(command(program, "pipe:0"), Some(bytes), "the input", reason)
}

/// The error when there is no ffmpeg to run.
pub(super) fn missing(what: &str, reason: &str) -> Error {
    let hint = if cfg!(target_os = "macos") {
        "install ffmpeg on PATH to handle it (brew install ffmpeg); sstem does not fetch it on macOS"
    } else {
        "ffmpeg on PATH would handle it"
    };
    Error::Input(format!("cannot decode {what}: {reason}. {hint}"))
}

fn command(program: &Path, input: &str) -> Command {
    let mut command = hidden_command(program);
    command
        .args(["-v", "error", "-i", input, "-f", "f32le", "-ac", "2", "-ar"])
        .arg(SAMPLE_RATE.to_string())
        .arg("pipe:1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn run(mut command: Command, feed: Option<&[u8]>, what: &str, reason: &str) -> Result<Pcm> {
    let mut child = command
        .spawn()
        .map_err(|e| Error::Input(format!("cannot start ffmpeg for {what}: {e}")))?;
    let stdin = child.stdin.take();
    let output = std::thread::scope(|scope| {
        // Feed on a thread: ffmpeg writes output while it reads, so one thread doing both can deadlock.
        if let (Some(mut stdin), Some(bytes)) = (stdin, feed) {
            scope.spawn(move || {
                // ffmpeg may quit early (bad input); its exit status tells the story.
                let _ = stdin.write_all(bytes);
            });
        }
        child.wait_with_output()
    })
    .map_err(|e| Error::Input(format!("ffmpeg failed on {what}: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.lines().last().unwrap_or("no message");
        return Err(Error::Input(format!(
            "cannot decode {what} (symphonia: {reason}; ffmpeg: {detail})"
        )));
    }
    let mut channels = [Vec::new(), Vec::new()];
    for &[a, b, c, d, e, f, g, h] in output.stdout.as_chunks::<8>().0 {
        channels[0].push(f32::from_le_bytes([a, b, c, d]));
        channels[1].push(f32::from_le_bytes([e, f, g, h]));
    }
    if channels[0].is_empty() {
        return Err(Error::Input(format!("{what} holds no audio")));
    }
    Ok(Pcm { channels })
}
