//! `separate`: every input of one batch, one result per input (P32).

use std::path::{Path, PathBuf};

use sstem_batch::{Batch, Input as BatchInput, Run, Separated, Target, sanitize};
use sstem_core::{CancellationToken, Options};

use crate::Backend;
use crate::contract::{
    ErrorInfo, ErrorKind, Event, InputResult, InputStatus, SeparateReport, StemFile,
};
use crate::exit;
use crate::inputs::{self, BaseNames, Input, Source};
use crate::output::Output;
use crate::run_options::RunOptions;

pub fn run(run: RunOptions, backend: &dyn Backend, out: &mut Output<'_>) -> SeparateReport {
    let cancel = CancellationToken::new();
    backend.watch_interrupt(&cancel);
    let options = Options {
        max_memory_mib: run.max_memory,
        ..run.setting.options()
    };
    let mut separation = Separation {
        batch: Batch::new(
            backend,
            Run {
                options,
                sample: run.sample,
                force: run.force,
                yt_dlp: run.yt_dlp,
            },
        ),
        sample: run.sample,
        out_dir: run.setting.out.unwrap_or_else(|| PathBuf::from(".")),
        bases: BaseNames::default(),
        cancel,
    };
    let inputs = inputs::expand(&run.inputs);
    out.name_inputs(inputs.iter().map(display_name).collect());
    let results = inputs
        .into_iter()
        .enumerate()
        .map(|(index, input)| {
            let result = match separation.separate(index, &input, out) {
                Ok(done) => succeeded(input.arg, separation.batch.model_id(), done),
                // Whatever broke after Ctrl+C, the caller stopped the run.
                Err(error) => failed(input.arg, separation.check_cancel().err().unwrap_or(error)),
            };
            out.emit_event(&Event::Done {
                input: index,
                status: result.status,
            });
            result
        })
        .collect();
    SeparateReport::new(results)
}

struct Separation<'a> {
    batch: Batch<&'a dyn Backend>,
    sample: bool,
    out_dir: PathBuf,
    bases: BaseNames,
    cancel: CancellationToken,
}

impl Separation<'_> {
    fn separate(
        &mut self,
        index: usize,
        input: &Input,
        out: &mut Output<'_>,
    ) -> Result<Separated, ErrorInfo> {
        // Before stdin is read, which can block.
        self.check_cancel()?;
        // A URL's name is claimed once its title is known; the others here, so an input that fails keeps its name.
        let (claimed, source) = match &input.source {
            Source::Invalid(message) => return Err(ErrorInfo::new(ErrorKind::Input, message)),
            Source::Url => (None, BatchInput::Url(&input.arg)),
            Source::Stdin => {
                let base = self.bases.claim("stdin");
                let bytes = out.read_stdin().map_err(|e| {
                    ErrorInfo::new(ErrorKind::Input, format!("cannot read stdin: {e}"))
                })?;
                (Some(base), BatchInput::Bytes(bytes))
            }
            Source::File(path) => (
                Some(self.bases.claim(&file_base(path)?)),
                BatchInput::File(path),
            ),
        };
        let Self {
            batch,
            sample,
            out_dir,
            bases,
            cancel,
        } = self;
        batch
            .separate(
                source,
                |track| {
                    let title = || track.source.map_or("", |source| source.title.as_str());
                    let base =
                        claimed.unwrap_or_else(|| bases.claim(&sanitize::base_name(title())));
                    Target {
                        dir: out_dir.clone(),
                        // A sample run gets its own names, so it never replaces the full track's outputs.
                        base: if *sample {
                            format!("{base}.sample")
                        } else {
                            base
                        },
                    }
                },
                cancel,
                &mut |event| {
                    if let Some(event) = contract_event(index, event) {
                        out.emit_event(&event);
                    }
                },
            )
            .map_err(|e| exit::batch_error(&e))
    }

    fn check_cancel(&self) -> Result<(), ErrorInfo> {
        if self.cancel.is_cancelled() {
            return Err(exit::core_error(&sstem_core::Error::Cancelled));
        }
        Ok(())
    }
}

/// `None` for what the contract does not report as an event: a URL's title is in the input's result.
fn contract_event(input: usize, event: sstem_batch::Event) -> Option<Event> {
    match event {
        sstem_batch::Event::Runtime(event) => Some(event.into()),
        sstem_batch::Event::Source(_) => None,
        sstem_batch::Event::Progress {
            fraction,
            eta_seconds,
        } => Some(Event::Progress {
            input,
            fraction,
            eta_seconds,
        }),
    }
}

fn succeeded(input: String, model_id: &str, done: Separated) -> InputResult {
    let stems = done.stems.into_iter().map(|stem| StemFile {
        name: stem.name,
        path: stem.path.display().to_string(),
    });
    InputResult {
        input,
        status: InputStatus::Ok,
        cached: done.cached,
        model: Some(model_id.to_owned()),
        device: done
            .placement
            .map(|(device, _)| device.name().to_ascii_lowercase()),
        precision: done.placement.map(|(_, precision)| precision.to_string()),
        stems: stems.collect(),
        sidecar: Some(done.sidecar.display().to_string()),
        source: done.source.map(Into::into),
        error: None,
    }
}

fn failed(input: String, error: ErrorInfo) -> InputResult {
    InputResult {
        input,
        status: InputStatus::Failed,
        cached: false,
        model: None,
        device: None,
        precision: None,
        stems: Vec::new(),
        sidecar: None,
        source: None,
        error: Some(error),
    }
}

/// What a person calls an input: its file name, else the argument.
fn display_name(input: &Input) -> String {
    let file_name = match &input.source {
        Source::File(path) => path.file_name(),
        Source::Stdin => return "stdin".to_owned(),
        Source::Url | Source::Invalid(_) => None,
    };
    file_name.map_or_else(
        || input.arg.clone(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn file_base(path: &Path) -> Result<String, ErrorInfo> {
    match path.file_stem() {
        Some(stem) => Ok(stem.to_string_lossy().into_owned()),
        None => Err(ErrorInfo::new(
            ErrorKind::Input,
            format!("{} has no file name", path.display()),
        )),
    }
}

/// Terminal text: one line per input, then its stem paths or its error.
pub fn human(report: &SeparateReport) -> String {
    let mut lines = Vec::new();
    for result in &report.results {
        match &result.error {
            Some(error) => lines.push(format!("{}: failed: {}", result.input, error.message)),
            None => {
                let cached = if result.cached { " (cached)" } else { "" };
                lines.push(format!("{}: ok{cached}", result.input));
                lines.extend(result.stems.iter().map(|s| format!("  {}", s.path)));
            }
        }
    }
    lines.join("\n")
}
