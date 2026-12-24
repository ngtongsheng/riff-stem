use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use ort::environment::Environment;

#[cfg(not(any(windows, target_os = "linux")))]
use crate::Device;
use crate::{Error, Result};

/// Where the libraries ONNX Runtime's CUDA provider needs live, so they load without touching `PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CudaDirs {
    /// Directory with ort's `CUDA_DYLIBS` (CUDA runtime, cuBLAS, cuFFT; NVRTC and cuRAND on Linux).
    pub cuda: PathBuf,
    /// Directory with the cuDNN 9 libraries.
    pub cudnn: PathBuf,
    /// Libraries those depend on that ort does not list (nvJitLink, NVRTC), loaded first, in this order.
    pub preload: Vec<PathBuf>,
}

struct Loaded {
    dylib: PathBuf,
    environment: Environment,
}

/// ONNX Runtime allows one library and one environment per process (D5), so every engine shares this one.
static LOADED: Mutex<Option<Loaded>> = Mutex::new(None);

/// Loads the ONNX Runtime library at `ort_dylib` and creates the process-wide environment. With `cuda`, the CUDA
/// and cuDNN libraries are loaded too (before any session) so the CUDA provider finds them.
///
/// Calling it again with the same library is a no-op apart from loading `cuda`; another library is an error.
pub fn init(ort_dylib: &Path, cuda: Option<CudaDirs>) -> Result<()> {
    let mut slot = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(loaded) = slot.as_ref()
        && loaded.dylib != ort_dylib
    {
        return Err(Error::AlreadyInitialised {
            loaded: loaded.dylib.clone(),
            requested: ort_dylib.to_path_buf(),
        });
    }
    if slot.is_none() {
        *slot = Some(load(ort_dylib)?);
    }
    // After the library: ort builds its errors through the ONNX Runtime API, and without a loaded library it would
    // load a default `onnxruntime` from the search path (or panic) to report a preload failure.
    if let Some(cuda) = cuda {
        preload_cuda(&cuda)?;
    }
    Ok(())
}

fn load(ort_dylib: &Path) -> Result<Loaded> {
    let environment = ort::init_from(ort_dylib)
        .map_err(|source| Error::LoadLibrary {
            path: ort_dylib.to_path_buf(),
            source,
        })?
        .with_name("sstem")
        .with_telemetry(false)
        // ONNX Runtime's default logger writes plain text to stderr, which callers read as NDJSON (cuDNN reports
        // every convolution plan it rejects as an error). Failures still come back as `Result`s.
        .with_logger(Arc::new(|_, _, _, _, _| {}))
        .build()
        .map_err(|source| Error::Ort {
            context: "creating the environment",
            source,
        })?;
    Ok(Loaded {
        dylib: ort_dylib.to_path_buf(),
        environment,
    })
}

pub(crate) fn environment() -> Result<Environment> {
    let slot = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    slot.as_ref()
        .map(|loaded| loaded.environment.clone())
        .ok_or(Error::NotInitialised)
}

#[cfg(any(windows, target_os = "linux"))]
fn preload_cuda(cuda: &CudaDirs) -> Result<()> {
    for path in &cuda.preload {
        ort::util::preload_dylib(path).map_err(|e| Error::CudaLibraries {
            source: ort::Error::new(format!("failed to preload `{}`: {e}", path.display())),
        })?;
    }
    ort::ep::cuda::preload_dylibs(Some(&cuda.cuda), Some(&cuda.cudnn))
        .map_err(|source| Error::CudaLibraries { source })?;
    // cuDNN loads its engine libraries by bare name at the first convolution, which the search path misses. Matmul
    // models never get there; MDX-Net's input convolution does (L2 #07). A library already in the process is found
    // by name, so preloading them is enough.
    let cudnn_error = |detail: String| Error::CudaLibraries {
        source: ort::Error::new(detail),
    };
    let entries = std::fs::read_dir(&cuda.cudnn)
        .map_err(|e| cudnn_error(format!("cannot list {}: {e}", cuda.cudnn.display())))?;
    let mut engines: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().contains("cudnn_engines"))
        })
        .collect();
    engines.sort();
    for path in engines {
        ort::util::preload_dylib(&path)
            .map_err(|e| cudnn_error(format!("failed to preload `{}`: {e}", path.display())))?;
    }
    Ok(())
}

/// ort only has the CUDA provider where ONNX Runtime ships one.
#[cfg(not(any(windows, target_os = "linux")))]
fn preload_cuda(_cuda: &CudaDirs) -> Result<()> {
    Err(Error::Unsupported {
        device: Device::Cuda,
    })
}
