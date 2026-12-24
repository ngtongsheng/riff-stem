//! The choices a saved setting holds, as `settings.json` spells them.

use serde::{Deserialize, Serialize};
use sstem_core::audio::Format;
use sstem_core::{Device, DeviceRequest, Precision};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatChoice {
    Wav,
    Flac,
    Mp3,
    M4a,
}

impl From<FormatChoice> for Format {
    fn from(format: FormatChoice) -> Self {
        match format {
            FormatChoice::Wav => Self::Wav,
            FormatChoice::Flac => Self::Flac,
            FormatChoice::Mp3 => Self::Mp3,
            FormatChoice::M4a => Self::M4a,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceChoice {
    Auto,
    Cuda,
    Coreml,
    Cpu,
}

impl From<DeviceChoice> for DeviceRequest {
    fn from(device: DeviceChoice) -> Self {
        match device {
            DeviceChoice::Auto => Self::Auto,
            DeviceChoice::Cuda => Self::Forced(Device::Cuda),
            DeviceChoice::Coreml => Self::Forced(Device::CoreMl),
            DeviceChoice::Cpu => Self::Forced(Device::Cpu),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrecisionChoice {
    Auto,
    Fp32,
    Fp16,
}

impl PrecisionChoice {
    /// `None` lets the runtime pick per device (P7).
    pub fn precision(self) -> Option<Precision> {
        match self {
            Self::Auto => None,
            Self::Fp32 => Some(Precision::Fp32),
            Self::Fp16 => Some(Precision::Fp16),
        }
    }
}
