//! The entry point core uses: GPU facts, the device chain, managed libraries, the model and the device lock in one
//! call (P10, P11, P15, D5, D8). `pull` fetches the same things without loading them.

use crate::gpu::{self, Gpu, Nvidia};
use crate::ort_lib::{self, OrtSet};
use crate::plan::{self, DeviceRequest};
use crate::registry::{ModelEntry, Precision, Registry};
use crate::{
    Cache, Device, DeviceLock, Engine, Error, Event, Ffmpeg, Options, Result, cuda, ffmpeg,
    find_ffmpeg, models,
};

/// Model `probe` counts toward the bytes still to download: the default preset.
const DEFAULT_PRESET: &str = "best";

/// One step down the chain: `device` failed with `reason` and `to` is tried next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallback {
    pub from: Device,
    pub to: Device,
    pub reason: String,
}

/// A model ready to run. Fields drop in order, so the session is gone before the device lock is released.
pub struct Loaded {
    pub engine: Engine,
    pub device: Device,
    pub precision: Precision,
    /// Chunks per `Engine::run` call (D8).
    pub batch: usize,
    pub fallbacks: Vec<Fallback>,
    pub lock: DeviceLock,
    /// What `batch` was planned from; `None` off CUDA, where it is always 1.
    budget: Option<Budget>,
}

#[derive(Debug, Clone, Copy)]
struct Budget {
    free_mib: u64,
    max_memory_mib: Option<u64>,
    vram_per_chunk_mib: u32,
}

impl Budget {
    fn batch(self, vram_per_chunk_mib: u32) -> usize {
        plan::batch_size(self.free_mib, self.max_memory_mib, vram_per_chunk_mib)
    }
}

impl Loaded {
    /// Plans `batch` again for a VR model that runs on windows of `window` frames (D9).
    pub fn plan_for_window(&mut self, window: u32) {
        if let Some(budget) = self.budget {
            self.batch = budget.batch(plan::window_vram_mib(budget.vram_per_chunk_mib, window));
        }
    }
}

/// What `doctor` shows (L4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// The NVIDIA driver's report, or why there is none.
    pub gpu: std::result::Result<Nvidia, String>,
    /// The device `auto` would try first that has what it needs; a load can still fall back from it.
    pub auto: Device,
    /// Libraries and the default model `auto` would still download, as `(what, bytes)`.
    pub downloads: Vec<(String, u64)>,
}

/// A part of the runtime that `pull` fetches beside the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// ONNX Runtime, plus the CUDA libraries with the CUDA set.
    Libraries(OrtSet),
    /// For M4A output and the formats sstem cannot read itself.
    Ffmpeg,
}

/// How `pull` gets a [`Part`]; tests record the calls instead of downloading.
type FetchPart<'a> = dyn FnMut(&Cache, Part, &mut dyn FnMut(Event)) -> Result<()> + 'a;

/// The machine facts `load`, `probe` and `pull` decide from. `detect` reads them; tests build their own.
#[derive(Debug, Clone)]
pub struct Host {
    pub registry: Registry,
    pub gpu: std::result::Result<Nvidia, String>,
}

/// `Host::detect()` then `Host::load`.
pub fn load(
    cache: &Cache,
    model_id: &str,
    precision: Option<Precision>,
    device: DeviceRequest,
    max_memory_mib: Option<u64>,
    events: &mut dyn FnMut(Event),
) -> Result<Loaded> {
    Host::detect()?.load(cache, model_id, precision, device, max_memory_mib, events)
}

/// `Host::detect()` then `Host::probe`.
pub fn probe(cache: &Cache) -> Result<Probe> {
    Ok(Host::detect()?.probe(cache))
}

/// What one `load` call asks of every device it tries.
struct Want<'a> {
    model: &'a ModelEntry,
    precision: Option<Precision>,
    max_memory_mib: Option<u64>,
}

/// Why a device step stopped: the device is unusable (try the next one) or the run cannot go on at all.
enum Stop {
    Device(Error),
    Fatal(Error),
}

impl Host {
    pub fn detect() -> Result<Self> {
        Ok(Self {
            registry: Registry::embedded()?,
            gpu: gpu::detect(),
        })
    }

    /// Loads `model_id` on the first device of the chain that works, emitting `Fallback` for each one that does
    /// not. A forced device fails with kind `DeviceForced` instead. An explicit `precision` the model lacks is an
    /// `Input` error; without one, GPUs get fp16 and the CPU fp32 (P7). `max_memory_mib` caps the CUDA batch.
    pub fn load(
        &self,
        cache: &Cache,
        model_id: &str,
        precision: Option<Precision>,
        request: DeviceRequest,
        max_memory_mib: Option<u64>,
        events: &mut dyn FnMut(Event),
    ) -> Result<Loaded> {
        let model = self.registry.get(model_id)?;
        if let Some(precision) = precision {
            choose_precision(model, Some(precision), Device::Cpu)?;
        }
        let chain = plan::chain(request);
        let mut ort = None;
        let mut fallbacks = Vec::new();
        for (i, &device) in chain.iter().enumerate() {
            let want = Want {
                model,
                precision,
                max_memory_mib,
            };
            let step = self.try_device(cache, &want, device, &mut ort, events);
            let error = match step {
                Ok(mut loaded) => {
                    loaded.fallbacks = fallbacks;
                    return Ok(loaded);
                }
                Err(Stop::Fatal(error)) => return Err(error),
                Err(Stop::Device(error)) => error,
            };
            if let DeviceRequest::Forced(_) = request {
                return Err(Error::DeviceForced {
                    device,
                    reason: error.to_string(),
                });
            }
            let Some(&next) = chain.get(i + 1) else {
                return Err(error);
            };
            let reason = error.to_string();
            events(Event::Fallback {
                from: device.name().to_owned(),
                to: next.name().to_owned(),
                reason: reason.clone(),
            });
            fallbacks.push(Fallback {
                from: device,
                to: next,
                reason,
            });
        }
        unreachable!("the device chain is never empty")
    }

    /// Fetches what a run of `model_id` on the device `auto` picks needs, so that run works without the network:
    /// the model (converted when it is a VR one), the device's libraries, and ffmpeg when PATH has none. Nothing
    /// cached is fetched again.
    pub fn pull(
        &self,
        cache: &Cache,
        model_id: &str,
        precision: Option<Precision>,
        events: &mut dyn FnMut(Event),
    ) -> Result<()> {
        let ffmpeg = find_ffmpeg(cache);
        self.pull_with(cache, model_id, precision, ffmpeg, events, &mut fetch_part)
    }

    /// `pull` with the runtime's state and downloader passed in, which tests replace.
    fn pull_with(
        &self,
        cache: &Cache,
        model_id: &str,
        precision: Option<Precision>,
        ffmpeg: Ffmpeg,
        events: &mut dyn FnMut(Event),
        fetch: &mut FetchPart,
    ) -> Result<()> {
        let device = self.auto_device();
        let model = self.registry.get(model_id)?;
        let precision = choose_precision(model, precision, device)?;
        models::pull(cache, &self.registry, &model.id, precision, events)?;
        let set = ort_set(device);
        if !ort_lib::missing(cache, set).is_empty() {
            fetch(cache, Part::Libraries(set), events)?;
        }
        if matches!(ffmpeg, Ffmpeg::Download(_)) {
            fetch(cache, Part::Ffmpeg, events)?;
        }
        Ok(())
    }

    /// The first device of the `auto` chain that this machine can try.
    fn auto_device(&self) -> Device {
        plan::chain(DeviceRequest::Auto)
            .into_iter()
            .find(|&d| d != Device::Cuda || self.cuda_gpu().is_ok())
            .unwrap_or(Device::Cpu)
    }

    pub fn probe(&self, cache: &Cache) -> Probe {
        let auto = self.auto_device();
        let mut downloads: Vec<(String, u64)> = ort_lib::missing(cache, ort_set(auto))
            .into_iter()
            .map(|(what, bytes)| (what.to_owned(), bytes))
            .collect();
        if let Ok(model) = self.registry.by_preset(DEFAULT_PRESET)
            && let Ok(precision) = choose_precision(model, None, auto)
            && models::path(cache, &self.registry, &model.id, precision).is_none()
        {
            downloads.push((
                format!("{} {precision}", model.id),
                model.files[&precision].size,
            ));
        }
        Probe {
            gpu: self.gpu.clone(),
            auto,
            downloads,
        }
    }

    fn cuda_gpu(&self) -> Result<&Gpu> {
        let reason = |reason: String| Error::DeviceUnavailable {
            device: Device::Cuda,
            reason,
        };
        let nvidia = self.gpu.as_ref().map_err(|r| reason(r.clone()))?;
        nvidia.cuda_gpu().map_err(reason)
    }

    fn try_device(
        &self,
        cache: &Cache,
        want: &Want,
        device: Device,
        ort: &mut Option<OrtSet>,
        events: &mut dyn FnMut(Event),
    ) -> std::result::Result<Loaded, Stop> {
        let free_mib = if device == Device::Cuda {
            Some(self.cuda_gpu().map_err(Stop::Device)?.memory_free_mib)
        } else {
            None
        };
        init_libraries(cache, device, ort, events).map_err(Stop::Device)?;
        let model = want.model;
        let precision = choose_precision(model, want.precision, device).map_err(Stop::Fatal)?;
        let path = models::pull(cache, &self.registry, &model.id, precision, events)
            .map_err(Stop::Fatal)?;
        // The lock is held before the session touches the device, and stays with the session (P15).
        let lock = DeviceLock::acquire(cache, &device.name().to_ascii_lowercase(), events)
            .map_err(Stop::Fatal)?;
        let engine_options = Options {
            gpu_mem_limit_mib: free_mib.and_then(plan::arena_limit_mib),
            ..Options::default()
        };
        let engine = Engine::load(&path, device, &engine_options)
            .map_err(|source| Stop::Device(Error::Engine { device, source }))?;
        let budget = free_mib.map(|free_mib| Budget {
            free_mib,
            max_memory_mib: want.max_memory_mib,
            vram_per_chunk_mib: model.files[&precision].vram_per_chunk_mib,
        });
        let batch = budget.map_or(1, |budget| budget.batch(budget.vram_per_chunk_mib));
        Ok(Loaded {
            engine,
            device,
            precision,
            batch,
            fallbacks: Vec::new(),
            lock,
            budget,
        })
    }
}

/// The CUDA library also has the CPU provider, so only CUDA needs that set.
fn ort_set(device: Device) -> OrtSet {
    if device == Device::Cuda {
        OrtSet::Cuda
    } else {
        OrtSet::Base
    }
}

/// Downloads and unpacks `part` without loading it.
fn fetch_part(cache: &Cache, part: Part, events: &mut dyn FnMut(Event)) -> Result<()> {
    match part {
        Part::Libraries(set) => {
            ort_lib::ensure(cache, set, events)?;
            if set == OrtSet::Cuda {
                cuda::ensure(cache, events)?;
            }
        }
        Part::Ffmpeg => {
            ffmpeg(cache, events)?;
        }
    }
    Ok(())
}

/// Loads ONNX Runtime once per process (D5): the CUDA set when CUDA is tried, since it also carries the CPU
/// provider; the base set otherwise. `ort` is the set this load already initialised.
fn init_libraries(
    cache: &Cache,
    device: Device,
    ort: &mut Option<OrtSet>,
    events: &mut dyn FnMut(Event),
) -> Result<()> {
    let engine_error = |source| Error::Engine { device, source };
    if device == Device::Cuda {
        if *ort != Some(OrtSet::Cuda) {
            let dylib = ort_lib::ensure(cache, OrtSet::Cuda, events)?;
            let dirs = cuda::ensure(cache, events)?;
            sstem_engine::init(&dylib, Some(dirs)).map_err(engine_error)?;
            *ort = Some(OrtSet::Cuda);
        }
        return Ok(());
    }
    if ort.is_none() {
        let dylib = ort_lib::ensure(cache, OrtSet::Base, events)?;
        match sstem_engine::init(&dylib, None) {
            // An earlier load in this process brought in a set; every set has the CPU provider.
            Ok(()) | Err(sstem_engine::Error::AlreadyInitialised { .. }) => {}
            Err(source) => return Err(engine_error(source)),
        }
        *ort = Some(OrtSet::Base);
    }
    Ok(())
}

/// An explicit precision must exist. The default is the device's (P7), else whatever file the model has.
fn choose_precision(
    model: &ModelEntry,
    requested: Option<Precision>,
    device: Device,
) -> Result<Precision> {
    let wanted = requested.unwrap_or_else(|| plan::default_precision(device));
    if model.files.contains_key(&wanted) {
        return Ok(wanted);
    }
    match (requested, model.files.keys().next()) {
        (None, Some(&any)) => Ok(any),
        _ => Err(Error::NoPrecision {
            id: model.id.clone(),
            precision: wanted.to_string(),
        }),
    }
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use std::fs;

    use sha2::{Digest, Sha256};

    use super::*;
    use crate::gpu::CudaVersion;

    /// A CUDA machine whose only model is already in the cache, so the model itself needs no server.
    fn cuda_host_with_cached_model(cache: &Cache) -> Host {
        let bytes = b"model";
        let dir = cache.models().join("tiny");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("tiny.onnx"), bytes).unwrap();
        let sha256: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let registry = Registry::parse(&format!(
            r#"
            [[model]]
            id = "tiny"
            arch = "mel-band-roformer"
            stems = ["a", "b"]
            licence = "MIT"
            source = "test"
            status = "runtime-tested"
            chunk = {{ n_fft = 256, hop = 64, dim_t = 129, num_overlap = 1 }}
            [model.files.fp32]
            file = "tiny.onnx"
            url = "http://127.0.0.1:9/tiny.onnx"
            size = {size}
            sha256 = "{sha256}"
            vram_per_chunk_mib = 100
            "#,
            size = bytes.len(),
        ))
        .unwrap();
        Host {
            registry,
            gpu: Ok(Nvidia {
                driver: "621.40".to_owned(),
                cuda_version: CudaVersion {
                    major: 13,
                    minor: 5,
                },
                gpus: vec![Gpu {
                    name: "Test GPU".to_owned(),
                    memory_total_mib: 16311,
                    memory_free_mib: 15900,
                }],
            }),
        }
    }

    #[test]
    fn pull_requests_the_runtime_once() {
        let temp = tempfile::tempdir().unwrap();
        let cache = Cache::new(temp.path());
        let host = cuda_host_with_cached_model(&cache);
        let pull = |ffmpeg| {
            let mut requested = Vec::new();
            host.pull_with(
                &cache,
                "tiny",
                None,
                ffmpeg,
                &mut |_| {},
                &mut |cache, part, _| {
                    requested.push(part);
                    // What a real fetch leaves behind.
                    if let Part::Libraries(set) = part {
                        fs::create_dir_all(ort_lib::dir(cache, set)).unwrap();
                        fs::create_dir_all(cuda::dir(cache)).unwrap();
                    }
                    Ok(())
                },
            )
            .unwrap();
            requested
        };

        assert_eq!(
            pull(Ffmpeg::Download(1)),
            [Part::Libraries(OrtSet::Cuda), Part::Ffmpeg]
        );
        assert_eq!(pull(Ffmpeg::Cached("ffmpeg".into())), []);
    }
}
