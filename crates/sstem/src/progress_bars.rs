//! Human progress on a terminal: one cliclack bar at a time. [`Plan`] decides without drawing; [`Bars`] draws.
//!
//! The bar draws on the process's stderr. A finished bar is removed, and the text that stays on screen is
//! written to the caller's writer.

use std::io::{self, Write};

use cliclack::ProgressBar;

use crate::contract::{Event, InputStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Subject {
    Download(String),
    Convert(String),
    Input(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Percent,
    Bytes,
    /// A download of unknown length, or a step without progress.
    Spinner,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Removes the active bar, if there is one.
    Close,
    Open {
        style: Style,
        length: u64,
    },
    Move {
        position: u64,
        message: String,
    },
    Line(String),
}

/// What the events so far have put on screen.
#[derive(Default)]
struct Plan {
    names: Vec<String>,
    active: Option<Subject>,
    /// The download last reported complete; its final event can arrive twice.
    downloaded: Option<String>,
}

impl Plan {
    fn steps(&mut self, event: &Event) -> Vec<Step> {
        match event {
            Event::Download { what, done, total } if *total > 0 && done == total => {
                if self.downloaded.as_ref() == Some(what) {
                    return Vec::new();
                }
                self.downloaded = Some(what.clone());
                self.ended(format!("downloaded {what}: {} MB", total >> 20))
            }
            Event::Download { what, done, total } => {
                self.downloaded = None;
                let (style, message) = if *total == 0 {
                    let message = format!("downloading {what}: {} MB", done >> 20);
                    (Style::Spinner, message)
                } else {
                    (Style::Bytes, format!("downloading {what}"))
                };
                let subject = Subject::Download(what.clone());
                self.moved(subject, style, *total, *done, message)
            }
            Event::Progress {
                input,
                fraction,
                eta_seconds,
            } => {
                let eta = eta_seconds.map_or(String::new(), |s| format!(", {s:.0} s left"));
                let message = format!("{}{eta}", self.name(*input));
                let percent = (fraction * 100.0).round() as u64;
                let subject = Subject::Input(*input);
                self.moved(subject, Style::Percent, 100, percent, message)
            }
            Event::Convert { what, done: true } => self.ended(format!("converted {what} to ONNX")),
            Event::Convert { what, done: false } => {
                let message = format!("converting {what} to ONNX");
                self.moved(
                    Subject::Convert(what.clone()),
                    Style::Spinner,
                    0,
                    0,
                    message,
                )
            }
            Event::Queued { position } => {
                self.ended(format!("waiting for the device: position {position}"))
            }
            Event::Fallback { from, to, reason } => {
                self.ended(format!("{from} failed ({reason}); using {to}"))
            }
            Event::Done { input, status } => {
                let outcome = match status {
                    InputStatus::Ok => "done",
                    InputStatus::Failed => "failed",
                };
                let line = format!("{}: {outcome}", self.name(*input));
                self.ended(line)
            }
        }
    }

    fn moved(
        &mut self,
        subject: Subject,
        style: Style,
        length: u64,
        position: u64,
        message: String,
    ) -> Vec<Step> {
        let mut steps = Vec::new();
        if self.active.as_ref() != Some(&subject) {
            self.active = Some(subject);
            steps.extend([Step::Close, Step::Open { style, length }]);
        }
        steps.push(Step::Move { position, message });
        steps
    }

    fn ended(&mut self, line: String) -> Vec<Step> {
        self.active = None;
        vec![Step::Close, Step::Line(line)]
    }

    fn name(&self, input: usize) -> String {
        let name = self.names.get(input).cloned();
        name.unwrap_or_else(|| format!("input {input}"))
    }
}

#[derive(Default)]
pub struct Bars {
    plan: Plan,
    bar: Option<ProgressBar>,
}

impl Bars {
    /// What to call each input, by the index its events carry.
    pub fn name_inputs(&mut self, names: Vec<String>) {
        self.plan.names = names;
    }

    pub fn show(&mut self, event: &Event, stderr: &mut dyn Write) -> io::Result<()> {
        for step in self.plan.steps(event) {
            match step {
                Step::Close => self.close(),
                Step::Open { style, length } => self.bar = Some(open(style, length)),
                Step::Move { position, message } => {
                    if let Some(bar) = &self.bar {
                        bar.set_message(message);
                        bar.set_position(position);
                    }
                }
                Step::Line(line) => writeln!(stderr, "{line}")?,
            }
        }
        Ok(())
    }

    /// Removes the active bar so that other text can follow.
    pub fn end(&mut self) {
        self.plan.active = None;
        self.close();
    }

    fn close(&mut self) {
        if let Some(bar) = self.bar.take() {
            bar.clear();
        }
    }
}

fn open(style: Style, length: u64) -> ProgressBar {
    let bar = ProgressBar::new(length);
    let bar = match style {
        Style::Percent => bar.with_template("{msg} [{bar:30.magenta}] {percent}%"),
        Style::Bytes => bar.with_download_template(),
        Style::Spinner => bar.with_spinner_template(),
    };
    // The message follows at once, in the first move.
    bar.start("");
    bar
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        Plan {
            names: vec!["a.wav".to_owned(), "b.wav".to_owned()],
            ..Plan::default()
        }
    }

    fn download(what: &str, done: u64, total: u64) -> Event {
        Event::Download {
            what: what.to_owned(),
            done,
            total,
        }
    }

    fn progress(input: usize, fraction: f64) -> Event {
        Event::Progress {
            input,
            fraction,
            eta_seconds: Some(12.4),
        }
    }

    fn moved(position: u64, message: &str) -> Step {
        Step::Move {
            position,
            message: message.to_owned(),
        }
    }

    fn line(text: &str) -> Step {
        Step::Line(text.to_owned())
    }

    fn opened(style: Style, length: u64) -> Step {
        Step::Open { style, length }
    }

    #[test]
    fn one_bar_per_input_named_after_its_file() {
        let mut plan = plan();
        assert_eq!(
            plan.steps(&progress(0, 0.25)),
            [
                Step::Close,
                opened(Style::Percent, 100),
                moved(25, "a.wav, 12 s left")
            ]
        );
        assert_eq!(
            plan.steps(&progress(0, 0.5)),
            [moved(50, "a.wav, 12 s left")]
        );
        assert_eq!(
            plan.steps(&progress(1, 0.01))[..2],
            [Step::Close, opened(Style::Percent, 100)]
        );
    }

    #[test]
    fn a_finished_input_leaves_one_line() {
        let mut plan = plan();
        plan.steps(&progress(0, 1.0));
        let done = Event::Done {
            input: 0,
            status: InputStatus::Failed,
        };
        assert_eq!(plan.steps(&done), [Step::Close, line("a.wav: failed")]);
        let unnamed = Event::Done {
            input: 7,
            status: InputStatus::Ok,
        };
        assert_eq!(plan.steps(&unnamed), [Step::Close, line("input 7: done")]);
    }

    #[test]
    fn a_download_ends_at_its_total_and_says_so_once() {
        let mut plan = plan();
        assert_eq!(
            plan.steps(&download("model", 1 << 20, 2 << 20))[1],
            opened(Style::Bytes, 2 << 20)
        );
        let complete = download("model", 2 << 20, 2 << 20);
        assert_eq!(
            plan.steps(&complete),
            [Step::Close, line("downloaded model: 2 MB")]
        );
        assert_eq!(plan.steps(&complete), []);
    }

    #[test]
    fn a_new_download_replaces_the_bar() {
        let mut plan = plan();
        plan.steps(&download("runtime", 1, 10));
        assert_eq!(
            plan.steps(&download("model", 1, 20))[..2],
            [Step::Close, opened(Style::Bytes, 20)]
        );
    }

    #[test]
    fn a_download_of_unknown_length_counts_on_a_spinner() {
        let mut plan = plan();
        assert_eq!(
            plan.steps(&download("yt-dlp", 0, 0)),
            [
                Step::Close,
                opened(Style::Spinner, 0),
                moved(0, "downloading yt-dlp: 0 MB")
            ]
        );
        assert_eq!(
            plan.steps(&download("yt-dlp", 3 << 20, 0)),
            [moved(3 << 20, "downloading yt-dlp: 3 MB")]
        );
    }

    #[test]
    fn a_conversion_is_a_step_with_a_closing_line() {
        let mut plan = plan();
        let convert = |done| Event::Convert {
            what: "m fp32".to_owned(),
            done,
        };
        assert_eq!(
            plan.steps(&convert(false)),
            [
                Step::Close,
                opened(Style::Spinner, 0),
                moved(0, "converting m fp32 to ONNX")
            ]
        );
        assert_eq!(
            plan.steps(&convert(true)),
            [Step::Close, line("converted m fp32 to ONNX")]
        );
    }

    #[test]
    fn a_notice_removes_the_bar_and_progress_opens_a_new_one() {
        let mut plan = plan();
        plan.steps(&progress(0, 0.1));
        let fallback = Event::Fallback {
            from: "cuda".to_owned(),
            to: "cpu".to_owned(),
            reason: "no device".to_owned(),
        };
        assert_eq!(
            plan.steps(&fallback),
            [Step::Close, line("cuda failed (no device); using cpu")]
        );
        assert_eq!(plan.steps(&progress(0, 0.2))[0], Step::Close);
        assert_eq!(
            plan.steps(&Event::Queued { position: 2 }),
            [Step::Close, line("waiting for the device: position 2")]
        );
    }
}
