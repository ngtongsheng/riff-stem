//! Commands and flags (P13, P33, D7).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use sstem_core::audio::Format;
use sstem_core::{check_aggression, check_window};
use sstem_runtime::{Device, DeviceRequest, Precision};

use crate::settings;

#[derive(Debug, Parser)]
#[command(
    name = "sstem",
    version,
    about = "Split songs into stems (vocals, instrumental)."
)]
pub struct Cli {
    /// Print one JSON object on stdout and NDJSON events on stderr, even on a terminal.
    #[arg(long, global = true)]
    pub json: bool,
    /// `None` is the guided run.
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Separate files, globs, URLs or `-` (stdin) into stems.
    Separate(Box<SeparateArgs>),
    /// List, download or remove models.
    #[command(subcommand)]
    Models(ModelsCommand),
    /// Show the GPU, the device `auto` picks, pending downloads, the cache and tools.
    Doctor,
    /// Print the JSON Schema of every output and the exit codes.
    Describe,
    /// Show or empty the cache.
    #[command(subcommand)]
    Cache(CacheCommand),
}

#[derive(Debug, Args)]
pub struct SeparateArgs {
    /// Files, globs, http(s) URLs, or `-` for stdin.
    #[arg(required = true)]
    pub inputs: Vec<String>,
    /// Preset (`best`, `fast`) or model id. Default: best.
    #[arg(long)]
    pub preset: Option<String>,
    /// Model id from `models list`, instead of a preset.
    #[arg(long, value_name = "ID", conflicts_with = "preset")]
    pub model: Option<String>,
    /// Stems to keep, comma-separated; all by default.
    #[arg(long, value_delimiter = ',')]
    pub stems: Option<Vec<String>>,
    /// Chunk overlap, 0 to 0.99, instead of the model's own (MDX-Net models only).
    #[arg(long, value_name = "FRACTION")]
    pub overlap: Option<f64>,
    /// Run the model on the inverted signal too and average, at twice the model time (MDX-Net models only).
    #[arg(long)]
    pub denoise: bool,
    /// Frames the network sees at once: 320, 512 or 1024; smaller is slower (VR Architecture models only). Default: 320.
    #[arg(long, value_name = "FRAMES", value_parser = parse_window)]
    pub window: Option<u32>,
    /// How strongly the model's own stem is extracted, -100 to 100 (VR Architecture models only). Default: 5.
    #[arg(long, value_name = "N", value_parser = parse_aggression, allow_hyphen_values = true)]
    pub aggression: Option<i32>,
    /// Average with a second pass over shifted windows, at twice the model time (VR Architecture models only).
    /// Default: off.
    #[arg(long)]
    pub tta: bool,
    /// Give long passages that belong wholly to the model's own stem to it without leftovers (VR Architecture models
    /// only). Default: off.
    #[arg(long)]
    pub post_process: bool,
    /// Keep the stems at the input's level instead of scaling loud ones down to a peak of 0.9. FLAC and M4A clip above
    /// 1.0.
    #[arg(long)]
    pub no_normalize: bool,
    /// Process only 30 s from the middle of the track; outputs are named `<name>.sample.<stem>.<ext>`.
    #[arg(long)]
    pub sample: bool,
    /// Output directory; the current one by default.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Output file format. Default: wav.
    #[arg(long, value_enum)]
    pub format: Option<FormatArg>,
    /// Where the model runs. Default: auto.
    #[arg(long, value_enum)]
    pub device: Option<DeviceArg>,
    /// Precision of the model weights. Default: auto.
    #[arg(long, value_enum)]
    pub precision: Option<PrecisionArg>,
    /// Apply the settings saved under NAME; a flag given here wins over them.
    #[arg(long, value_name = "NAME", value_parser = settings::parse_name)]
    pub settings: Option<String>,
    /// Save this run's output folder, format, model and its method settings, stems, --no-normalize, device and
    /// precision as NAME.
    #[arg(long, value_name = "NAME", value_parser = settings::parse_name)]
    pub save_as: Option<String>,
    /// Separate again even when matching outputs exist.
    #[arg(long)]
    pub force: bool,
    /// Cap on GPU memory to plan batches for, in MiB.
    #[arg(long, value_name = "MIB")]
    pub max_memory: Option<u64>,
    /// yt-dlp to use for URLs instead of the managed one.
    #[arg(long, value_name = "PATH")]
    pub yt_dlp: Option<PathBuf>,
}

pub fn parse_window(text: &str) -> Result<u32, String> {
    let window = text
        .parse()
        .map_err(|_| format!("`{text}` is not 320, 512 or 1024"))?;
    check_window(window).map_err(|e| e.to_string())?;
    Ok(window)
}

pub fn parse_aggression(text: &str) -> Result<i32, String> {
    let aggression = text
        .parse()
        .map_err(|_| format!("`{text}` is not a whole number, such as 5"))?;
    check_aggression(aggression).map_err(|e| e.to_string())?;
    Ok(aggression)
}

#[derive(Debug, Subcommand)]
pub enum ModelsCommand {
    /// Every runnable model and which precisions are downloaded.
    List {
        /// Also list the models that are not supported yet.
        #[arg(long)]
        all: bool,
    },
    /// Download a model (by id or preset) and the runtime it needs: device libraries, and ffmpeg when PATH has none.
    Pull {
        model: String,
        /// `auto`: the precision this machine would use.
        #[arg(long, value_enum, default_value_t = PrecisionArg::Auto)]
        precision: PrecisionArg,
    },
    /// Remove every file of a model.
    Rm { model: String },
}

#[derive(Debug, Subcommand)]
pub enum CacheCommand {
    /// Print the cache root.
    Dir,
    /// Delete everything in the cache, without asking.
    Clear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatArg {
    Wav,
    Flac,
    /// 320 kbps CBR.
    Mp3,
    /// AAC-LC 256 kbps, encoded by ffmpeg.
    M4a,
}

impl From<FormatArg> for Format {
    fn from(format: FormatArg) -> Self {
        match format {
            FormatArg::Wav => Self::Wav,
            FormatArg::Flac => Self::Flac,
            FormatArg::Mp3 => Self::Mp3,
            FormatArg::M4a => Self::M4a,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceArg {
    Auto,
    Cuda,
    Coreml,
    Cpu,
}

impl From<DeviceArg> for DeviceRequest {
    fn from(device: DeviceArg) -> Self {
        match device {
            DeviceArg::Auto => Self::Auto,
            DeviceArg::Cuda => Self::Forced(Device::Cuda),
            DeviceArg::Coreml => Self::Forced(Device::CoreMl),
            DeviceArg::Cpu => Self::Forced(Device::Cpu),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrecisionArg {
    Auto,
    Fp32,
    Fp16,
}

impl PrecisionArg {
    /// `None` lets the runtime pick per device (P7).
    pub fn precision(self) -> Option<Precision> {
        match self {
            Self::Auto => None,
            Self::Fp32 => Some(Precision::Fp32),
            Self::Fp16 => Some(Precision::Fp16),
        }
    }
}
