use std::path::Path;

use ndarray::{Array4, ArrayView4, Ix4};
use ort::{
    session::{
        Session,
        builder::{AutoDevicePolicy, SessionBuilder},
    },
    value::TensorRef,
};

use crate::{Device, Error, Result, error::classify, library::environment};

/// Session settings. The default is the strict fp32 setup the spike gate measures.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// TF32 matrix maths on CUDA. Off by default so fp32 results match PyTorch with TF32 off (D4).
    pub tf32: bool,
    /// GPU index for CUDA and DirectML.
    pub device_id: i32,
    /// Caps the CUDA memory arena. Without a cap the arena takes the whole card, and the next kernel launch or copy
    /// fails with a raw CUDA out-of-memory that leaves the process unusable; with one, an oversized batch fails
    /// cleanly in the allocator and a smaller one can run (L2 #07).
    pub gpu_mem_limit_mib: Option<u64>,
}

/// A loaded model with a fixed-rank fp32 input and output, bound to one execution provider.
pub struct Engine {
    session: Session,
    device: Device,
}

impl Engine {
    /// Loads `path` on `device`. A provider that cannot register is an error; there is no CPU fallback. Needs
    /// [`init`](crate::init) first.
    pub fn load(path: impl AsRef<Path>, device: Device, options: &Options) -> Result<Self> {
        let session = session_builder(device, options)?
            .commit_from_file(path)
            .map_err(ort_error("loading the model"))?;
        let (inputs, outputs) = (session.inputs().len(), session.outputs().len());
        if inputs != 1 || outputs != 1 {
            return Err(Error::ModelContract { inputs, outputs });
        }
        Ok(Self { session, device })
    }

    /// The execution provider this session registered. Registration fails loudly, so this is the
    /// requested device, never a silent fallback.
    pub fn active_device(&self) -> Device {
        self.device
    }

    /// Runs one batch through the model. Input and output are `[batch, rows, frames, 2]` spectrograms.
    pub fn run(&mut self, batch: ArrayView4<f32>) -> Result<Array4<f32>> {
        let batch = batch.as_standard_layout();
        let input =
            TensorRef::from_array_view(&batch).map_err(ort_error("building the input tensor"))?;
        let outputs = self
            .session
            .run(ort::inputs![input])
            .map_err(ort_error("running the model"))?;
        let output = outputs[0]
            .try_extract_array::<f32>()
            .map_err(ort_error("reading the output tensor"))?;
        let got = output.ndim();
        output
            .into_dimensionality::<Ix4>()
            .map(|view| view.to_owned())
            .map_err(|_| Error::OutputRank { got })
    }
}

/// A session builder that uses `device` and nothing else besides the CPU.
fn session_builder(device: Device, options: &Options) -> Result<SessionBuilder> {
    let mut builder = Session::builder(&environment()?).map_err(ort_error("creating a session"))?;
    // ort's default policy adds CoreML on macOS to any session that names no provider, the CPU's included.
    builder = builder
        .with_auto_device(AutoDevicePolicy::PreferCPU)
        .map_err(builder_error("turning off automatic device selection"))?;
    if let Some(provider) = device.provider(options)? {
        builder = builder.with_execution_providers([provider]).map_err(|e| {
            Error::ProviderRegistration {
                device,
                source: ort::Error::new(e.message()),
            }
        })?;
    }
    if device == Device::DirectMl {
        // DirectML needs sequential execution without the memory-pattern optimisation.
        builder = builder
            .with_memory_pattern(false)
            .map_err(builder_error("configuring DirectML"))?;
        builder = builder
            .with_parallel_execution(false)
            .map_err(builder_error("configuring DirectML"))?;
    }
    Ok(builder)
}

fn ort_error(context: &'static str) -> impl Fn(ort::Error) -> Error {
    move |source| classify(context, source)
}

fn builder_error(context: &'static str) -> impl Fn(ort::Error<SessionBuilder>) -> Error {
    move |e| Error::Ort {
        context,
        source: ort::Error::new(e.message()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ONNX Runtime's profile names the provider of every node it ran.
    #[test]
    fn cpu_sessions_run_every_node_on_the_cpu() {
        let dylib = std::env::var_os("ORT_DYLIB_PATH")
            .expect("ORT_DYLIB_PATH must name the ONNX Runtime library; run bash scripts/check.sh");
        crate::init(Path::new(&dylib), None).expect("ONNX Runtime loads");
        let prefix = std::env::temp_dir().join(format!("riff-stem-cpu-{}", std::process::id()));
        let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/onnx/tiny.onnx");
        let session = session_builder(Device::Cpu, &Options::default())
            .expect("CPU session builder")
            .with_profiling(&prefix)
            .expect("profiling")
            .commit_from_file(model)
            .expect("tiny model loads");
        let mut engine = Engine {
            session,
            device: Device::Cpu,
        };
        let input = Array4::<f32>::ones((1, 258, 129, 2));
        engine.run(input.view()).expect("run");
        let path = engine.session.end_profiling().expect("profile");
        let profile = std::fs::read_to_string(&path).expect("read profile");
        std::fs::remove_file(&path).expect("remove profile");

        let mut providers: Vec<&str> = profile
            .split("\"provider\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').nth(1))
            .collect();
        providers.sort_unstable();
        providers.dedup();
        assert_eq!(providers, ["CPUExecutionProvider"]);
    }
}
