use std::{
    path::Path,
    sync::{Mutex, PoisonError},
};

use ndarray::{Array4, ArrayView4, Ix4};
use ort::{
    environment::Environment,
    session::{Session, builder::SessionBuilder},
    value::TensorRef,
};

use crate::{Device, Error, Result};

/// Session settings. The default is the strict fp32 setup the spike gate measures.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// TF32 matrix maths on CUDA. Off by default so fp32 results match PyTorch with TF32 off (D4).
    pub tf32: bool,
    /// GPU index for CUDA and DirectML.
    pub device_id: i32,
}

/// A loaded model with a fixed-rank fp32 input and output, bound to one execution provider.
pub struct Engine {
    session: Session,
    device: Device,
}

impl Engine {
    /// Loads `path` on `device`. A provider that cannot register is an error; there is no CPU fallback.
    pub fn load(path: impl AsRef<Path>, device: Device, options: &Options) -> Result<Self> {
        let mut builder =
            Session::builder(&environment()?).map_err(ort_error("creating a session"))?;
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
        let session = builder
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

fn ort_error(context: &'static str) -> impl Fn(ort::Error) -> Error {
    move |source| Error::Ort { context, source }
}

fn builder_error(context: &'static str) -> impl Fn(ort::Error<SessionBuilder>) -> Error {
    move |e| Error::Ort {
        context,
        source: ort::Error::new(e.message()),
    }
}

/// ONNX Runtime allows one environment per process, so every engine shares this one.
fn environment() -> Result<Environment> {
    static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);
    let mut slot = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(environment) = slot.as_ref() {
        return Ok(environment.clone());
    }
    let environment = ort::init()
        .with_name("riff-stem")
        .with_telemetry(false)
        .build()
        .map_err(ort_error("creating the environment"))?;
    *slot = Some(environment.clone());
    Ok(environment)
}
