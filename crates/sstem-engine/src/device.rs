use core::fmt;

use ort::ep::{ExecutionProvider, ExecutionProviderDispatch};

use crate::{Error, Options, Result};

/// Execution provider to run a model on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Device {
    Cuda,
    DirectMl,
    CoreMl,
    Cpu,
}

impl Device {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cuda => "CUDA",
            Self::DirectMl => "DirectML",
            Self::CoreMl => "CoreML",
            Self::Cpu => "CPU",
        }
    }

    /// Provider to register on the session; `None` for the CPU, which ONNX Runtime always has.
    /// Registration errors out instead of falling back, so a registered provider is the active one.
    pub(crate) fn provider(self, options: &Options) -> Result<Option<ExecutionProviderDispatch>> {
        match self {
            Self::Cpu => Ok(None),
            Self::Cuda => cuda(options).map(Some),
            Self::DirectMl => direct_ml(options).map(Some),
            Self::CoreMl => core_ml().map(Some),
        }
    }
}

impl fmt::Display for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

fn ensure_available<E: ExecutionProvider>(device: Device) -> Result<()> {
    let available = E::is_available().map_err(|source| Error::Ort {
        context: "listing execution providers",
        source,
    })?;
    if available {
        Ok(())
    } else {
        Err(Error::ProviderUnavailable { device })
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn cuda(options: &Options) -> Result<ExecutionProviderDispatch> {
    use ort::ep::{ArenaExtendStrategy, CUDA};

    ensure_available::<CUDA>(Device::Cuda)?;
    // TF32 is set explicitly: ONNX Runtime's own default is on, and the spike gate needs it off (D4).
    // The default power-of-two arena growth reserves ~14.7 GB for the Mel-Roformer fp32 chunk on a 16 GB card and
    // the Windows driver then pages VRAM: warm demix 16.4 s vs 6.5 s with exact-size growth (task 06).
    let mut provider = CUDA::default()
        .with_device_id(options.device_id)
        .with_tf32(options.tf32)
        .with_arena_extend_strategy(ArenaExtendStrategy::SameAsRequested);
    if let Some(mib) = options.gpu_mem_limit_mib {
        let bytes = usize::try_from(mib.saturating_mul(1 << 20)).unwrap_or(usize::MAX);
        provider = provider.with_memory_limit(bytes);
    }
    Ok(provider.build().error_on_failure())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn cuda(_options: &Options) -> Result<ExecutionProviderDispatch> {
    Err(Error::Unsupported {
        device: Device::Cuda,
    })
}

#[cfg(windows)]
fn direct_ml(options: &Options) -> Result<ExecutionProviderDispatch> {
    use ort::ep::DirectML;

    ensure_available::<DirectML>(Device::DirectMl)?;
    Ok(DirectML::default()
        .with_device_id(options.device_id)
        .build()
        .error_on_failure())
}

#[cfg(not(windows))]
fn direct_ml(_options: &Options) -> Result<ExecutionProviderDispatch> {
    Err(Error::Unsupported {
        device: Device::DirectMl,
    })
}

#[cfg(target_os = "macos")]
fn core_ml() -> Result<ExecutionProviderDispatch> {
    use ort::ep::CoreML;

    ensure_available::<CoreML>(Device::CoreMl)?;
    Ok(CoreML::default().build().error_on_failure())
}

#[cfg(not(target_os = "macos"))]
fn core_ml() -> Result<ExecutionProviderDispatch> {
    Err(Error::Unsupported {
        device: Device::CoreMl,
    })
}
