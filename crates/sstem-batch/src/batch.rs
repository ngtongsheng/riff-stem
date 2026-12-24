//! One run: every input through one lazily loaded model (P13, D8).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use sstem_core::audio::{self, Pcm};
use sstem_core::{CancellationToken, Device, Options, Precision, Separator, StemAudio, Stems};
use sstem_runtime::{Cache, Registry, SourceMeta};

use crate::progress::Throttle;
use crate::{Backend, Error, ErrorKind, Result, UrlSource, sidecar};

/// Length of the excerpt a sample run separates.
const SAMPLE_FRAMES: usize = 30 * audio::SAMPLE_RATE as usize;

/// What holds for every input of a batch.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub options: Options,
    /// Separate only 30 s from the middle of each input.
    pub sample: bool,
    /// Separate again even when matching outputs exist.
    pub force: bool,
    /// yt-dlp to use for URLs instead of the managed one.
    pub yt_dlp: Option<PathBuf>,
}

/// Where one input's audio comes from.
#[derive(Debug, Clone)]
pub enum Input<'a> {
    File(&'a Path),
    /// An encoded audio file already in memory.
    Bytes(Vec<u8>),
    Url(&'a str),
}

/// What is known about an input when its outputs get their place.
#[derive(Debug)]
pub struct Track<'a> {
    /// SHA-256 of the encoded audio, as [`recorded_input`](crate::recorded_input) returns it.
    pub sha256: &'a str,
    /// Present for a URL.
    pub source: Option<&'a SourceMeta>,
}

/// Stems go to `<dir>/<base>.<stem>.<ext>`, the sidecar beside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub dir: PathBuf,
    pub base: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A download, a conversion, a wait for the device or a device fallback.
    Runtime(sstem_runtime::Event),
    /// A URL's title is known; its audio is still to be fetched.
    Source(SourceMeta),
    Progress {
        /// 0.0 to 1.0.
        fraction: f64,
        eta_seconds: Option<f64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemFile {
    /// The model's stem name, such as `vocals`.
    pub name: String,
    pub path: PathBuf,
}

/// One input's stems on disk, separated now or found through the sidecar.
#[derive(Debug, Clone, PartialEq)]
pub struct Separated {
    /// Present for a URL.
    pub source: Option<SourceMeta>,
    pub stems: Vec<StemFile>,
    pub sidecar: PathBuf,
    pub cached: bool,
    /// Where the model ran; `None` for a cached result.
    pub placement: Option<(Device, Precision)>,
}

enum Model {
    Unloaded,
    Loaded(Box<Separator>),
    /// Kept so later inputs fail the same way instead of loading again (D8).
    Failed(Error),
}

enum Downloader {
    Unresolved,
    Ready(Box<dyn UrlSource>),
    /// Kept so later URLs fail the same way instead of resolving again.
    Failed(Error),
}

/// An input's encoded audio. Bytes are read once, for both the hash and the decode.
enum Audio<'a> {
    File(&'a Path),
    Bytes(Vec<u8>),
}

impl Audio<'_> {
    fn sha256(&self) -> Result<String> {
        match self {
            Self::File(path) => sidecar::hash_file(path).map_err(|e| {
                Error::new(
                    ErrorKind::Input,
                    format!("cannot read {}: {e}", path.display()),
                )
            }),
            Self::Bytes(bytes) => Ok(sidecar::hash_bytes(bytes)),
        }
    }

    fn decode(
        &self,
        cache: Option<&Cache>,
        events: &mut dyn FnMut(sstem_runtime::Event),
    ) -> Result<Pcm> {
        Ok(match self {
            Self::File(path) => audio::load_path_with(path, cache, events),
            Self::Bytes(bytes) => audio::load_bytes_with(bytes, cache, events),
        }?)
    }
}

/// Separates inputs one at a time. The model loads for the first input that needs it and stays loaded, holding the
/// device lock, until [`Batch::unload`] or the drop.
pub struct Batch<B> {
    backend: B,
    run: Run,
    model_id: String,
    model: Model,
    downloader: Downloader,
}

impl<B: Backend> Batch<B> {
    pub fn new(backend: B, run: Run) -> Self {
        Self {
            backend,
            model_id: model_id(&run.options.model),
            run,
            model: Model::Unloaded,
            downloader: Downloader::Unresolved,
        }
    }

    /// The registry id behind the run's preset or id.
    pub fn model_id(&self) -> &str {
        &self.model_id
    }

    /// Frees the model's memory and the device lock, and forgets a failed load. The next input loads again.
    pub fn unload(&mut self) {
        self.model = Model::Unloaded;
    }

    /// Separates `input` and writes its stems where `place` says. `place` is called once the audio is there, so it
    /// knows a URL's title; its folder is created when the stems are written. After a cancel every failure is
    /// `Cancelled`. A cancel before the stems are written leaves no output. The next input needs a new token.
    pub fn separate(
        &mut self,
        input: Input<'_>,
        place: impl FnOnce(&Track<'_>) -> Target,
        cancel: &CancellationToken,
        events: &mut dyn FnMut(Event),
    ) -> Result<Separated> {
        self.separate_uncancelled(input, place, cancel, events)
            // Whatever broke after the cancel, the caller stopped the input.
            .map_err(|error| check(cancel).err().unwrap_or(error))
    }

    fn separate_uncancelled(
        &mut self,
        input: Input<'_>,
        place: impl FnOnce(&Track<'_>) -> Target,
        cancel: &CancellationToken,
        events: &mut dyn FnMut(Event),
    ) -> Result<Separated> {
        check(cancel)?;
        let (source, audio) = match input {
            Input::File(path) => (None, Audio::File(path)),
            Input::Bytes(bytes) => (None, Audio::Bytes(bytes)),
            Input::Url(url) => {
                let (meta, bytes) = self.fetch(url, cancel, events)?;
                (Some(meta), Audio::Bytes(bytes))
            }
        };
        let sha256 = audio.sha256()?;
        let Target { dir, base } = place(&Track {
            sha256: &sha256,
            source: source.as_ref(),
        });
        let options = &self.run.options;
        let key = sidecar::Key::new(sha256, self.model_id.clone(), options, self.run.sample);
        let sidecar = sidecar::path(&dir, &base);
        if !self.run.force
            && let Some(stems) = sidecar::read(&sidecar, &key)
        {
            return Ok(Separated {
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
        let mut runtime_events = |event| events(Event::Runtime(event));
        // Decoded before the load, so an unreadable input never costs a model download.
        let mut pcm = audio.decode(options.cache.as_ref(), &mut runtime_events)?;
        drop(audio);
        if self.run.sample {
            pcm.keep_middle(SAMPLE_FRAMES);
        }
        let format = options.format;
        audio::prepare_write(format, options.cache.as_ref(), &mut runtime_events)?;
        // The load can download a model.
        check(cancel)?;
        let separator = self.separator(&mut runtime_events)?;
        let started = Instant::now();
        let mut throttle = Throttle::default();
        let mut progress = |fraction| {
            if let Some(update) = throttle.update(fraction, started.elapsed()) {
                events(Event::Progress {
                    fraction: update.fraction,
                    eta_seconds: update.eta_seconds,
                });
            }
        };
        let stems = separator.separate_pcm(&pcm, &mut progress, cancel)?;
        drop(pcm);
        // The separator does not look at the token after its last batch.
        check(cancel)?;
        let placement = separator.placement();
        sidecar::remove(&sidecar).map_err(|e| sidecar_error(&sidecar, &e))?;
        let stems = stem_files(separator.write_stems(stems, &dir, &base, format)?);
        sidecar::write(&sidecar, key, &stems).map_err(|e| sidecar_error(&sidecar, &e))?;
        Ok(Separated {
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
        cancel: &CancellationToken,
        events: &mut dyn FnMut(Event),
    ) -> Result<(SourceMeta, Vec<u8>)> {
        let mut runtime_events = |event| events(Event::Runtime(event));
        if let Downloader::Unresolved = self.downloader {
            let resolved = self.backend.url_source(
                self.run.yt_dlp.as_deref(),
                self.run.options.cache.as_ref(),
                &mut runtime_events,
            );
            self.downloader = match resolved {
                Ok(source) => Downloader::Ready(source),
                Err(e) => Downloader::Failed(e.into()),
            };
        }
        let source = match &self.downloader {
            Downloader::Ready(source) => source,
            Downloader::Failed(error) => return Err(error.clone()),
            Downloader::Unresolved => unreachable!("the resolve above set the state"),
        };
        let (meta, mut stream) = source.open(url, &mut runtime_events)?;
        events(Event::Source(meta.clone()));
        let mut bytes = Vec::new();
        let mut chunk = vec![0; 64 * 1024];
        // The stream's end checks yt-dlp's exit status, so a read error is a failed download.
        loop {
            // Nothing else tells yt-dlp to stop; dropping the stream does.
            check(cancel)?;
            match stream.read(&mut chunk) {
                Ok(0) => return Ok((meta, bytes)),
                Ok(read) => bytes.extend_from_slice(&chunk[..read]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => {
                    let message = format!("cannot fetch {url}: {e}");
                    return Err(Error::new(ErrorKind::Source, message));
                }
            }
        }
    }

    fn separator(
        &mut self,
        events: &mut dyn FnMut(sstem_runtime::Event),
    ) -> Result<&mut Separator> {
        if let Model::Unloaded = self.model {
            self.model = match self.backend.load(&self.run.options, events) {
                Ok(separator) => Model::Loaded(Box::new(separator)),
                Err(e) => Model::Failed(e.into()),
            };
        }
        match &mut self.model {
            Model::Loaded(separator) => Ok(separator),
            Model::Failed(error) => Err(error.clone()),
            Model::Unloaded => unreachable!("the load above set the state"),
        }
    }
}

fn check(cancel: &CancellationToken) -> Result<()> {
    if cancel.is_cancelled() {
        return Err(sstem_core::Error::Cancelled.into());
    }
    Ok(())
}

fn sidecar_error(path: &Path, error: &std::io::Error) -> Error {
    Error::new(
        ErrorKind::Output,
        format!("cannot write {}: {error}", path.display()),
    )
}

fn stem_files(stems: Stems) -> Vec<StemFile> {
    stems
        .into_iter()
        .filter_map(|stem| match stem.audio {
            StemAudio::File(path) => Some(StemFile {
                name: stem.name,
                path,
            }),
            StemAudio::Pcm(_) => None,
        })
        .collect()
}

/// An unknown name stays as it is; the load rejects it.
fn model_id(name: &str) -> String {
    let id = Registry::embedded()
        .ok()
        .and_then(|registry| registry.find(name).ok().map(|m| m.id.clone()));
    id.unwrap_or_else(|| name.to_owned())
}
