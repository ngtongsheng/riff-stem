//! `separate`: every input through one lazily loaded model (P13, D8), one result per input (P32).

use std::path::{Path, PathBuf};
use std::time::Instant;

use riff_stem_core::audio::{self, Pcm};
use riff_stem_core::{CancellationToken, Options, Separator, StemAudio, Stems};
use riff_stem_runtime::Registry;

use crate::Backend;
use crate::cli::SeparateArgs;
use crate::contract::{
    ErrorInfo, ErrorKind, Event, InputResult, InputStatus, SeparateReport, StemFile,
};
use crate::exit;
use crate::inputs::{self, BaseNames, Input, Source};
use crate::output::Output;
use crate::progress::Throttle;

pub fn run(args: SeparateArgs, backend: &dyn Backend, out: &mut Output<'_>) -> SeparateReport {
    let mut batch = Batch {
        options: Options {
            model: args.preset,
            device: args.device.into(),
            precision: args.precision.precision(),
            max_memory_mib: args.max_memory,
            stems: args.stems,
            format: args.format.into(),
            cache: None,
        },
        out_dir: args.out.unwrap_or_else(|| PathBuf::from(".")),
        backend,
        model: Model::Unloaded,
        bases: BaseNames::default(),
    };
    let results = inputs::expand(&args.inputs)
        .into_iter()
        .enumerate()
        .map(|(index, input)| {
            let result = match batch.separate(index, &input, out) {
                Ok(stems) => batch.succeeded(input.arg, stems),
                Err(error) => failed(input.arg, error),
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

enum Model {
    Unloaded,
    Loaded(Box<Separator>),
    /// Kept so later inputs fail the same way instead of loading again (D8).
    Failed(ErrorInfo),
}

struct Batch<'a> {
    options: Options,
    out_dir: PathBuf,
    backend: &'a dyn Backend,
    model: Model,
    bases: BaseNames,
}

impl Batch<'_> {
    fn separate(
        &mut self,
        index: usize,
        input: &Input,
        out: &mut Output<'_>,
    ) -> Result<Vec<StemFile>, ErrorInfo> {
        let base = match &input.source {
            Source::Invalid(message) => return Err(ErrorInfo::new(ErrorKind::Input, message)),
            Source::Url => {
                return Err(ErrorInfo::new(
                    ErrorKind::Input,
                    "URL inputs are not supported yet",
                ));
            }
            Source::Stdin => self.bases.claim("stdin"),
            Source::File(path) => self.bases.claim(&file_base(path)?),
        };
        if let Model::Failed(error) = &self.model {
            return Err(error.clone());
        }
        // Decoded before the load, so an unreadable input never costs a model download.
        let pcm = decode(&input.source, out)?;
        let separator = self.separator(out)?;
        let started = Instant::now();
        let mut throttle = Throttle::default();
        let mut progress = |fraction| {
            if let Some(update) = throttle.update(fraction, started.elapsed()) {
                out.emit_event(&Event::Progress {
                    input: index,
                    fraction: update.fraction,
                    eta_seconds: update.eta_seconds,
                });
            }
        };
        let stems = separator
            .separate_pcm(&pcm, &mut progress, &CancellationToken::new())
            .map_err(|e| exit::core_error(&e))?;
        drop(pcm);
        let format = self.options.format;
        let Model::Loaded(separator) = &self.model else {
            unreachable!("separation ran, so the model is loaded");
        };
        let written = separator
            .write_stems(stems, &self.out_dir, &base, format)
            .map_err(|e| exit::core_error(&e))?;
        Ok(stem_files(written))
    }

    fn separator(&mut self, out: &mut Output<'_>) -> Result<&mut Separator, ErrorInfo> {
        if let Model::Unloaded = self.model {
            let loaded = self
                .backend
                .load(&self.options, &mut |event| out.emit_event(&event.into()));
            self.model = match loaded {
                Ok(separator) => Model::Loaded(Box::new(separator)),
                Err(e) => Model::Failed(exit::core_error(&e)),
            };
        }
        match &mut self.model {
            Model::Loaded(separator) => Ok(separator),
            Model::Failed(error) => Err(error.clone()),
            Model::Unloaded => unreachable!("the load above set the state"),
        }
    }

    fn succeeded(&self, input: String, stems: Vec<StemFile>) -> InputResult {
        InputResult {
            input,
            status: InputStatus::Ok,
            cached: false,
            model: model_id(&self.options.model),
            device: None,
            precision: None,
            stems,
            sidecar: None,
            source: None,
            error: None,
        }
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

fn file_base(path: &Path) -> Result<String, ErrorInfo> {
    match path.file_stem() {
        Some(stem) => Ok(stem.to_string_lossy().into_owned()),
        None => Err(ErrorInfo::new(
            ErrorKind::Input,
            format!("{} has no file name", path.display()),
        )),
    }
}

fn decode(source: &Source, out: &mut Output<'_>) -> Result<Pcm, ErrorInfo> {
    let decoded = match source {
        Source::File(path) => audio::load_path(path),
        _ => {
            let bytes = out
                .read_stdin()
                .map_err(|e| ErrorInfo::new(ErrorKind::Input, format!("cannot read stdin: {e}")))?;
            audio::load_bytes(&bytes)
        }
    };
    decoded.map_err(|e| exit::core_error(&e))
}

fn stem_files(stems: Stems) -> Vec<StemFile> {
    stems
        .into_iter()
        .filter_map(|stem| match stem.audio {
            StemAudio::File(path) => Some(StemFile {
                name: stem.name,
                path: path.display().to_string(),
            }),
            StemAudio::Pcm(_) => None,
        })
        .collect()
}

/// The registry id behind a preset or id; the load has already accepted the name.
fn model_id(name: &str) -> Option<String> {
    let registry = Registry::embedded().ok()?;
    let model = registry.by_preset(name).or_else(|_| registry.get(name));
    model.ok().map(|m| m.id.clone())
}

/// Terminal text: one line per input, then its stem paths or its error.
pub fn human(report: &SeparateReport) -> String {
    let mut lines = Vec::new();
    for result in &report.results {
        match &result.error {
            Some(error) => lines.push(format!("{}: failed: {}", result.input, error.message)),
            None => {
                lines.push(format!("{}: ok", result.input));
                lines.extend(result.stems.iter().map(|s| format!("  {}", s.path)));
            }
        }
    }
    lines.join("\n")
}
