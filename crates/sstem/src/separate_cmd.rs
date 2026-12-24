//! `separate`: every input through one lazily loaded model (P13, D8), one result per input (P32).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use sstem_core::audio::{self, Pcm};
use sstem_core::{CancellationToken, Device, Options, Precision, Separator, StemAudio, Stems};
use sstem_runtime::{Registry, SourceMeta};

use crate::Backend;
use crate::backend::UrlSource;
use crate::contract::{
    ErrorInfo, ErrorKind, Event, InputResult, InputStatus, SeparateReport, SourceInfo, StemFile,
};
use crate::exit;
use crate::inputs::{self, BaseNames, Input, Source};
use crate::output::Output;
use crate::progress::Throttle;
use crate::run_options::RunOptions;
use crate::{sanitize, sidecar};

/// Length of the `--sample` excerpt.
const SAMPLE_FRAMES: usize = 30 * audio::SAMPLE_RATE as usize;

pub fn run(run: RunOptions, backend: &dyn Backend, out: &mut Output<'_>) -> SeparateReport {
    let cancel = CancellationToken::new();
    backend.watch_interrupt(&cancel);
    let setting = run.setting;
    let mut batch = Batch {
        options: Options {
            model: setting.model,
            device: setting.device.into(),
            precision: setting.precision.precision(),
            max_memory_mib: run.max_memory,
            stems: setting.stems,
            overlap: setting.overlap,
            denoise: setting.denoise,
            window: setting.window,
            aggression: setting.aggression,
            tta: setting.tta,
            post_process: setting.post_process,
            no_normalize: setting.no_normalize,
            format: setting.format.into(),
            ..Options::default()
        },
        force: run.force,
        sample: run.sample,
        out_dir: setting.out.unwrap_or_else(|| PathBuf::from(".")),
        backend,
        model: Model::Unloaded,
        yt_dlp: run.yt_dlp,
        downloader: Downloader::Unresolved,
        bases: BaseNames::default(),
        cancel,
    };
    let inputs = inputs::expand(&run.inputs);
    out.name_inputs(inputs.iter().map(display_name).collect());
    let results = inputs
        .into_iter()
        .enumerate()
        .map(|(index, input)| {
            let result = match batch.separate(index, &input, out) {
                Ok(done) => batch.succeeded(input.arg, done),
                // Whatever broke after Ctrl+C, the caller stopped the run.
                Err(error) => failed(input.arg, batch.check_cancel().err().unwrap_or(error)),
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

enum Downloader {
    Unresolved,
    Ready(Box<dyn UrlSource>),
    /// Kept so later URLs fail the same way instead of resolving again.
    Failed(ErrorInfo),
}

/// One input's stems on disk, separated now or found through the sidecar.
struct Done {
    source: Option<SourceInfo>,
    stems: Vec<StemFile>,
    sidecar: PathBuf,
    cached: bool,
    /// Where the model ran; `None` for a cached result.
    placement: Option<(Device, Precision)>,
}

/// An input's encoded audio. Stdin is read once, for both the hash and the decode.
enum Audio<'a> {
    File(&'a Path),
    Bytes(Vec<u8>),
}

impl Audio<'_> {
    fn sha256(&self) -> Result<String, ErrorInfo> {
        match self {
            Self::File(path) => sidecar::hash_file(path).map_err(|e| {
                ErrorInfo::new(
                    ErrorKind::Input,
                    format!("cannot read {}: {e}", path.display()),
                )
            }),
            Self::Bytes(bytes) => Ok(sidecar::hash_bytes(bytes)),
        }
    }

    fn decode(&self, events: &mut dyn FnMut(sstem_runtime::Event)) -> Result<Pcm, ErrorInfo> {
        match self {
            Self::File(path) => audio::load_path_with(path, None, events),
            Self::Bytes(bytes) => audio::load_bytes_with(bytes, None, events),
        }
        .map_err(|e| exit::core_error(&e))
    }
}

struct Batch<'a> {
    options: Options,
    force: bool,
    sample: bool,
    out_dir: PathBuf,
    backend: &'a dyn Backend,
    model: Model,
    yt_dlp: Option<PathBuf>,
    downloader: Downloader,
    bases: BaseNames,
    cancel: CancellationToken,
}

impl Batch<'_> {
    fn separate(
        &mut self,
        index: usize,
        input: &Input,
        out: &mut Output<'_>,
    ) -> Result<Done, ErrorInfo> {
        self.check_cancel()?;
        let mut source = None;
        let (base, audio) = match &input.source {
            Source::Invalid(message) => return Err(ErrorInfo::new(ErrorKind::Input, message)),
            Source::Url => {
                let (meta, bytes) = self.fetch(&input.arg, out)?;
                let base = self.bases.claim(&sanitize::base_name(&meta.title));
                source = Some(SourceInfo {
                    url: meta.url,
                    title: meta.title,
                    duration: meta.duration,
                });
                (base, Audio::Bytes(bytes))
            }
            Source::Stdin => {
                let base = self.bases.claim("stdin");
                let bytes = out.read_stdin().map_err(|e| {
                    ErrorInfo::new(ErrorKind::Input, format!("cannot read stdin: {e}"))
                })?;
                (base, Audio::Bytes(bytes))
            }
            Source::File(path) => (self.bases.claim(&file_base(path)?), Audio::File(path)),
        };
        // A sample run gets its own names, so it never replaces the full track's outputs.
        let base = if self.sample {
            format!("{base}.sample")
        } else {
            base
        };
        let key = sidecar::Key::new(
            audio.sha256()?,
            model_id(&self.options.model),
            &self.options,
            self.sample,
        );
        let sidecar = sidecar::path(&self.out_dir, &base);
        if !self.force
            && let Some(stems) = sidecar::read(&sidecar, &key)
        {
            return Ok(Done {
                source,
                stems,
                sidecar,
                cached: true,
                placement: None,
            });
        }
        if let Model::Failed(error) = &self.model {
            return Err(error.clone());
        }
        // Decoded before the load, so an unreadable input never costs a model download.
        let mut pcm = audio.decode(&mut |event| out.emit_event(&event.into()))?;
        drop(audio);
        if self.sample {
            pcm.keep_middle(SAMPLE_FRAMES);
        }
        audio::prepare_write(self.options.format, None, &mut |event| {
            out.emit_event(&event.into());
        })
        .map_err(|e| exit::core_error(&e))?;
        // The load can download a model.
        self.check_cancel()?;
        let cancel = self.cancel.clone();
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
            .separate_pcm(&pcm, &mut progress, &cancel)
            .map_err(|e| exit::core_error(&e))?;
        drop(pcm);
        // The separator does not look at the token after its last batch.
        self.check_cancel()?;
        let format = self.options.format;
        let Model::Loaded(separator) = &self.model else {
            unreachable!("separation ran, so the model is loaded");
        };
        let placement = separator.placement();
        sidecar::remove(&sidecar).map_err(|e| sidecar_error(&sidecar, &e))?;
        let written = separator
            .write_stems(stems, &self.out_dir, &base, format)
            .map_err(|e| exit::core_error(&e))?;
        let stems = stem_files(written);
        sidecar::write(&sidecar, key, &stems).map_err(|e| sidecar_error(&sidecar, &e))?;
        Ok(Done {
            source,
            stems,
            sidecar,
            cached: false,
            placement,
        })
    }

    /// All of `url`'s audio. yt-dlp is resolved on the first call.
    fn fetch(
        &mut self,
        url: &str,
        out: &mut Output<'_>,
    ) -> Result<(SourceMeta, Vec<u8>), ErrorInfo> {
        let mut events = |event: sstem_runtime::Event| out.emit_event(&event.into());
        if let Downloader::Unresolved = self.downloader {
            self.downloader = match self.backend.url_source(self.yt_dlp.as_deref(), &mut events) {
                Ok(source) => Downloader::Ready(source),
                Err(e) => Downloader::Failed(exit::runtime_error(&e)),
            };
        }
        let source = match &self.downloader {
            Downloader::Ready(source) => source,
            Downloader::Failed(error) => return Err(error.clone()),
            Downloader::Unresolved => unreachable!("the resolve above set the state"),
        };
        let (meta, mut stream) = source
            .open(url, &mut events)
            .map_err(|e| exit::runtime_error(&e))?;
        let mut bytes = Vec::new();
        let mut chunk = vec![0; 64 * 1024];
        // The stream's end checks yt-dlp's exit status, so a read error is a failed download.
        loop {
            // yt-dlp gets no Ctrl+C of its own; dropping the stream stops it.
            self.check_cancel()?;
            match stream.read(&mut chunk) {
                Ok(0) => return Ok((meta, bytes)),
                Ok(read) => bytes.extend_from_slice(&chunk[..read]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => {
                    let message = format!("cannot fetch {url}: {e}");
                    return Err(ErrorInfo::new(ErrorKind::Source, message));
                }
            }
        }
    }

    fn check_cancel(&self) -> Result<(), ErrorInfo> {
        if self.cancel.is_cancelled() {
            return Err(exit::core_error(&sstem_core::Error::Cancelled));
        }
        Ok(())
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

    fn succeeded(&self, input: String, done: Done) -> InputResult {
        InputResult {
            input,
            status: InputStatus::Ok,
            cached: done.cached,
            model: Some(model_id(&self.options.model)),
            device: done
                .placement
                .map(|(device, _)| device.name().to_ascii_lowercase()),
            precision: done.placement.map(|(_, precision)| precision.to_string()),
            stems: done.stems,
            sidecar: Some(done.sidecar.display().to_string()),
            source: done.source,
            error: None,
        }
    }
}

fn sidecar_error(path: &Path, error: &std::io::Error) -> ErrorInfo {
    ErrorInfo::new(
        ErrorKind::Output,
        format!("cannot write {}: {error}", path.display()),
    )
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

/// The registry id behind a preset or id. An unknown name stays as it is; the load rejects it.
fn model_id(name: &str) -> String {
    let id = Registry::embedded()
        .ok()
        .and_then(|registry| registry.find(name).ok().map(|m| m.id.clone()));
    id.unwrap_or_else(|| name.to_owned())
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
