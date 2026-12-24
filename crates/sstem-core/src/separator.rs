//! The public separation API (P20, D9): load a model once, separate many inputs.

use std::fs;
use std::path::{Path, PathBuf};

use sstem_runtime::{
    Cache, ChunkParams, Device, DeviceRequest, Event, Host, ModelEntry, Precision,
};

use crate::audio::{self, Format, Pcm};
use crate::denoise::Denoise;
use crate::pipeline::{self, ModelStage, Network};
use crate::scheme::Scheme;
use crate::vr::{self, Vr};
use crate::{CancellationToken, Error, Result};

/// What to separate with and how to write it.
#[derive(Debug, Clone)]
pub struct Options {
    /// Preset (`best`) or model id.
    pub model: String,
    pub device: DeviceRequest,
    /// `None`: fp16 on GPUs, fp32 on the CPU (P7).
    pub precision: Option<Precision>,
    /// Caps the GPU memory the batch size is planned for.
    pub max_memory_mib: Option<u64>,
    /// Stems to keep, by the model's stem names; `None` keeps all. An unknown name is an Input error.
    pub stems: Option<Vec<String>>,
    /// Chunk overlap fraction in `0..=0.99` instead of the model's own; MDX-Net models only.
    pub overlap: Option<f64>,
    /// Average the network over the spectrogram and its negation, at twice the model time; MDX-Net models only.
    pub denoise: bool,
    /// Frames the network sees at once: 320 (`None`), 512 or 1024. Smaller is slower and can be better; VR models only.
    pub window: Option<u32>,
    /// How strongly the model's own stem is extracted, from -100 to 100 (`None`: 5); VR models only.
    pub aggression: Option<i32>,
    /// Average the mask with a second pass over shifted windows, at twice the model time; VR models only.
    pub tta: bool,
    /// Give long passages that belong wholly to the model's own stem to it without leftovers; VR models only.
    pub post_process: bool,
    /// Keep the stems at the input's level instead of scaling peaks above 0.9 down to it. FLAC and M4A still clip
    /// above 1.0.
    pub no_normalize: bool,
    pub format: Format,
    /// `None`: `Cache::from_env()`.
    pub cache: Option<Cache>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            model: "best".to_owned(),
            device: DeviceRequest::Auto,
            precision: None,
            max_memory_mib: None,
            stems: None,
            overlap: None,
            denoise: false,
            window: None,
            aggression: None,
            tta: false,
            post_process: false,
            no_normalize: false,
            format: Format::Wav,
            cache: None,
        }
    }
}

impl Options {
    /// Whether `model` can run with these stems and method options; a mismatch is an Input error.
    pub fn check(&self, model: &ModelEntry) -> Result<()> {
        stem_names(&model.stems)?;
        keep(&model.stems, self.stems.as_deref())?;
        tuned(&model.chunk, self)?;
        Ok(())
    }
}

/// One separated stem.
#[derive(Debug, Clone, PartialEq)]
pub struct Stem {
    /// The model's stem name, such as `vocals`.
    pub name: String,
    pub audio: StemAudio,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StemAudio {
    Pcm(Pcm),
    /// Written by [`Separator::write_stems`].
    File(PathBuf),
}

/// The kept stems, in the model's order.
pub type Stems = Vec<Stem>;

/// The maths around the network.
enum Method {
    Chunks(Scheme),
    Vr(Vr),
}

impl Method {
    fn split(&self, input: &Pcm, no_normalize: bool, stage: ModelStage) -> Result<[Pcm; 2]> {
        match self {
            Self::Chunks(scheme) => scheme.split(input, no_normalize, |plan, audio| {
                pipeline::demix(plan, audio, stage)
            }),
            Self::Vr(vr) => vr.split(input, no_normalize, stage),
        }
    }
}

/// A loaded model plus the maths around it. Holds the device lock until dropped.
pub struct Separator {
    network: Box<dyn Network>,
    method: Method,
    /// Model stem names: the network's stem, then the residual.
    names: [String; 2],
    keep: [bool; 2],
    batch: usize,
    no_normalize: bool,
    format: Format,
    cache: Option<Cache>,
    placement: Option<(Device, Precision)>,
}

impl Separator {
    /// Loads `options.model` on the first usable device (`Host::detect()` then [`Separator::load_on`]).
    pub fn load(options: &Options, events: &mut dyn FnMut(Event)) -> Result<Self> {
        Self::load_on(&Host::detect()?, options, events)
    }

    /// Loads with the given machine facts and registry. `events` gets downloads, queueing and device fallbacks.
    pub fn load_on(host: &Host, options: &Options, events: &mut dyn FnMut(Event)) -> Result<Self> {
        let registry = &host.registry;
        let model = registry.find(&options.model)?;
        // Checked before anything downloads.
        options.check(model)?;
        let cache = match &options.cache {
            Some(cache) => cache.clone(),
            None => Cache::from_env()?,
        };
        let mut loaded = host.load(
            &cache,
            &model.id,
            options.precision,
            options.device,
            options.max_memory_mib,
            events,
        )?;
        if let ChunkParams::Vr(_) = model.chunk {
            loaded.plan_for_window(options.window.unwrap_or(vr::DEFAULT_WINDOW));
        }
        let batch = loaded.batch;
        let placement = Some((loaded.device, loaded.precision));
        let separator =
            Self::with_network(Box::new(loaded), &model.chunk, &model.stems, batch, options)?;
        Ok(Self {
            placement,
            ..separator
        })
    }

    /// A separator around any [`Network`]; `stems` are the model's two stem names, network stem first. Uses
    /// `options.stems`, `options.format`, `options.no_normalize`, `options.cache` and the method options only.
    pub fn with_network(
        network: Box<dyn Network>,
        chunk: &ChunkParams,
        stems: &[String],
        batch: usize,
        options: &Options,
    ) -> Result<Self> {
        let chunk = tuned(chunk, options)?;
        let network = if options.denoise {
            Box::new(Denoise(network))
        } else {
            network
        };
        let names = stem_names(stems)?;
        let method = match &chunk {
            ChunkParams::Roformer(chunk) => Method::Chunks(Scheme::roformer(chunk)?),
            ChunkParams::Mdx(chunk) => Method::Chunks(Scheme::mdx(chunk)?),
            ChunkParams::Vr(chunk) => Method::Vr(Vr::new(chunk, &names[0], options)?),
        };
        Ok(Self {
            network,
            method,
            names,
            keep: keep(stems, options.stems.as_deref())?,
            batch: batch.max(1),
            no_normalize: options.no_normalize,
            format: options.format,
            cache: options.cache.clone(),
            placement: None,
        })
    }

    /// The device and precision the model loaded with; `None` for a [`Separator::with_network`] one.
    pub fn placement(&self) -> Option<(Device, Precision)> {
        self.placement
    }

    /// Chunks per model call; smaller after an out-of-memory split.
    pub fn batch(&self) -> usize {
        self.batch
    }

    /// Decodes `input`, separates it and writes `<out_dir>/<input stem>.<stem>.<ext>` (P14). An input only ffmpeg
    /// reads, and M4A output, fetch it when PATH has none (events dropped).
    pub fn separate_file(
        &mut self,
        input: &Path,
        out_dir: &Path,
        progress: &mut dyn FnMut(f64),
        cancel: &CancellationToken,
    ) -> Result<Stems> {
        let base = input
            .file_stem()
            .ok_or_else(|| Error::Input(format!("{} has no file name", input.display())))?
            .to_string_lossy()
            .into_owned();
        let pcm = audio::load_path_with(input, self.cache.as_ref(), &mut |_| {})?;
        audio::prepare_write(self.format, self.cache.as_ref(), &mut |_| {})?;
        let stems = self.separate_pcm(&pcm, progress, cancel)?;
        self.write_stems(stems, out_dir, &base, self.format)
    }

    /// Separates audio already in memory. `progress` gets the fraction of chunks done, ending with 1.0.
    pub fn separate_pcm(
        &mut self,
        pcm: &Pcm,
        progress: &mut dyn FnMut(f64),
        cancel: &CancellationToken,
    ) -> Result<Stems> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let Self {
            network,
            method,
            batch,
            no_normalize,
            ..
        } = self;
        let stage = ModelStage {
            network: network.as_mut(),
            batch,
            progress: &mut *progress,
            cancel,
        };
        let separated = method.split(pcm, *no_normalize, stage)?;
        progress(1.0);
        Ok(separated
            .into_iter()
            .zip(&self.names)
            .zip(self.keep)
            .filter(|(_, keep)| *keep)
            .map(|((pcm, name), _)| Stem {
                name: name.clone(),
                audio: StemAudio::Pcm(pcm),
            })
            .collect())
    }

    /// Writes each in-memory stem to `<out_dir>/<base_name>.<stem>.<ext>` through `.part` and a rename (D5),
    /// creating `out_dir`. Stems already on disk are passed through.
    pub fn write_stems(
        &self,
        stems: Stems,
        out_dir: &Path,
        base_name: &str,
        format: Format,
    ) -> Result<Stems> {
        fs::create_dir_all(out_dir).map_err(|e| Error::output(out_dir, e))?;
        stems
            .into_iter()
            .map(|stem| {
                let StemAudio::Pcm(pcm) = &stem.audio else {
                    return Ok(stem);
                };
                let path =
                    out_dir.join(format!("{base_name}.{}.{}", stem.name, format.extension()));
                audio::write_with(&path, pcm, format, self.cache.as_ref(), &mut |_| {})?;
                Ok(Stem {
                    name: stem.name,
                    audio: StemAudio::File(path),
                })
            })
            .collect()
    }
}

/// One-shot file separation (P20): load (events dropped), then [`Separator::separate_file`].
pub fn separate(
    input: &Path,
    out_dir: &Path,
    options: &Options,
    progress: &mut dyn FnMut(f64),
    cancel: &CancellationToken,
) -> Result<Stems> {
    load_checked(options, cancel)?.separate_file(input, out_dir, progress, cancel)
}

/// One-shot in-memory separation (P20's PCM variant): load (events dropped), then [`Separator::separate_pcm`].
pub fn separate_pcm(
    pcm: &Pcm,
    options: &Options,
    progress: &mut dyn FnMut(f64),
    cancel: &CancellationToken,
) -> Result<Stems> {
    load_checked(options, cancel)?.separate_pcm(pcm, progress, cancel)
}

/// Load with the cancel checks around it (D10); the separate methods check again after it.
fn load_checked(options: &Options, cancel: &CancellationToken) -> Result<Separator> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Separator::load(options, &mut |_| {})
}

/// The model's chunk parameters with the overlap applied. A method option that is out of range or belongs to another
/// method is an Input error (D8).
fn tuned(chunk: &ChunkParams, options: &Options) -> Result<ChunkParams> {
    let mdx_options = options.overlap.is_some() || options.denoise;
    let vr_options = options.window.is_some()
        || options.aggression.is_some()
        || options.tta
        || options.post_process;
    if mdx_options && !matches!(chunk, ChunkParams::Mdx(_)) {
        return Err(Error::Input(
            "overlap and denoise apply to MDX-Net models only".to_owned(),
        ));
    }
    if vr_options && !matches!(chunk, ChunkParams::Vr(_)) {
        return Err(Error::Input(
            "window, aggression, tta and post-process apply to VR models only".to_owned(),
        ));
    }
    options.window.map_or(Ok(()), vr::check_window)?;
    options.aggression.map_or(Ok(()), vr::check_aggression)?;
    let mut chunk = chunk.clone();
    if let (ChunkParams::Mdx(mdx), Some(overlap)) = (&mut chunk, options.overlap) {
        check_overlap(overlap)?;
        mdx.overlap = overlap;
    }
    Ok(chunk)
}

/// The range of [`Options::overlap`].
pub fn check_overlap(overlap: f64) -> Result<()> {
    if (0.0..=0.99).contains(&overlap) {
        Ok(())
    } else {
        Err(Error::Input(format!(
            "overlap must be between 0 and 0.99, got {overlap}"
        )))
    }
}

fn stem_names(stems: &[String]) -> Result<[String; 2]> {
    match stems {
        [first, second] => Ok([first.clone(), second.clone()]),
        _ => Err(Error::Input(format!(
            "the model lists {} stems; separation needs exactly two",
            stems.len()
        ))),
    }
}

fn keep(stems: &[String], wanted: Option<&[String]>) -> Result<[bool; 2]> {
    let Some(wanted) = wanted else {
        return Ok([true; 2]);
    };
    if let Some(unknown) = wanted.iter().find(|w| !stems.contains(w)) {
        return Err(Error::Input(format!(
            "unknown stem `{unknown}`; this model has {}",
            stems.join(", ")
        )));
    }
    if wanted.is_empty() {
        return Err(Error::Input("no stems requested".to_owned()));
    }
    Ok([0, 1].map(|i| stems.get(i).is_some_and(|s| wanted.contains(s))))
}
