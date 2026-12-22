//! Output modes (D4): JSON or human text on stdout, NDJSON or human text on stderr.

use std::io::{self, Read, Write};

use crate::contract::{Body, Event, Report};

/// The process's streams and whether each output is a terminal.
pub struct Io<'a> {
    pub stdin: &'a mut dyn Read,
    pub stdin_tty: bool,
    pub stdout: &'a mut dyn Write,
    pub stdout_tty: bool,
    pub stderr: &'a mut dyn Write,
    pub stderr_tty: bool,
}

pub struct Output<'a> {
    io: Io<'a>,
    json_stdout: bool,
    json_stderr: bool,
    /// A `\r` progress line is on stderr and needs a newline before other text.
    line_open: bool,
}

impl<'a> Output<'a> {
    pub fn new(io: Io<'a>, json: bool) -> Self {
        Self {
            json_stdout: json || !io.stdout_tty,
            json_stderr: json || !io.stderr_tty,
            io,
            line_open: false,
        }
    }

    /// All of stdin, for a `-` input.
    pub fn read_stdin(&mut self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.io.stdin.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn json_stdout(&self) -> bool {
        self.json_stdout
    }

    /// Events are advisory: a closed stderr must not fail the run, which the stdout report still decides.
    pub fn emit_event(&mut self, event: &Event) {
        let _ = self.write_event(event);
    }

    fn write_event(&mut self, event: &Event) -> io::Result<()> {
        if self.json_stderr {
            let line = serde_json::to_string(event).map_err(io::Error::other)?;
            return writeln!(self.io.stderr, "{line}");
        }
        match event {
            Event::Download { what, done, total } => self.progress_line(&format!(
                "downloading {what}: {} / {} MB",
                done >> 20,
                total >> 20
            )),
            Event::Progress {
                input,
                fraction,
                eta_seconds,
            } => {
                let eta = eta_seconds.map_or(String::new(), |s| format!(", {s:.0} s left"));
                self.progress_line(&format!("input {input}: {:.0}%{eta}", fraction * 100.0))
            }
            Event::Queued { position } => {
                self.line(&format!("waiting for the device: position {position}"))
            }
            Event::Fallback { from, to, reason } => {
                self.line(&format!("{from} failed ({reason}); using {to}"))
            }
            Event::Done { input, status } => self.line(&format!("input {input}: {status:?}")),
        }
    }

    fn progress_line(&mut self, text: &str) -> io::Result<()> {
        self.line_open = true;
        write!(self.io.stderr, "\r{text}\x1b[K")?;
        self.io.stderr.flush()
    }

    fn line(&mut self, text: &str) -> io::Result<()> {
        self.close_line()?;
        writeln!(self.io.stderr, "{text}")
    }

    fn close_line(&mut self) -> io::Result<()> {
        if std::mem::take(&mut self.line_open) {
            writeln!(self.io.stderr)?;
        }
        Ok(())
    }

    /// Prints the run's one stdout object, or its human text with any failure on stderr.
    pub fn finish(&mut self, report: &Report) -> io::Result<()> {
        self.close_line()?;
        if self.json_stdout {
            let text = serde_json::to_string(report).map_err(io::Error::other)?;
            writeln!(self.io.stdout, "{text}")?;
            return self.io.stdout.flush();
        }
        if let Some(error) = report.body.error() {
            writeln!(self.io.stderr, "error: {}", error.message)?;
        }
        let text = human(report)?;
        if !text.is_empty() {
            writeln!(self.io.stdout, "{text}")?;
        }
        self.io.stdout.flush()
    }

    /// Text printed as is on stdout, such as `--help`.
    pub fn plain(&mut self, text: &str) -> io::Result<()> {
        write!(self.io.stdout, "{text}")?;
        self.io.stdout.flush()
    }

    /// Text for a terminal user, such as clap's own rendering of a flag error.
    pub fn human_error(&mut self, text: &str) -> io::Result<()> {
        self.close_line()?;
        write!(self.io.stderr, "{text}")
    }
}

fn human(report: &Report) -> io::Result<String> {
    Ok(match &report.body {
        Body::Cache(cache) => match cache.bytes_freed {
            Some(bytes) => {
                let mut text = format!("freed {bytes} bytes from {}", cache.root);
                for path in &cache.failed_paths {
                    text.push_str(&format!("\nnot deleted (in use): {path}"));
                }
                text
            }
            None => cache.root.clone(),
        },
        Body::Models(models) => crate::models_cmd::human(models),
        Body::Doctor(doctor) => crate::doctor_cmd::human(doctor),
        Body::Separate(separate) => crate::separate_cmd::human(separate),
        Body::Error(_) => String::new(),
        // Commands without their own text yet show their report.
        _ => serde_json::to_string_pretty(report).map_err(io::Error::other)?,
    })
}
