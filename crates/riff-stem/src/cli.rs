//! Commands and flags (P13, P33, D7).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use riff_stem_core::audio::Format;
use riff_stem_runtime::{Device, DeviceRequest, Precision};

#[derive(Debug, Parser)]
#[command(
    name = "riff-stem",
    version,
    about = "Split songs into stems (vocals, instrumental)."
)]
pub struct Cli {
    /// Print one JSON object on stdout and NDJSON events on stderr, even on a terminal.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Separate files, globs, URLs or `-` (stdin) into stems.
    Separate(SeparateArgs),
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
    /// Preset (`best`, `fast`) or model id.
    #[arg(long, default_value = "best")]
    pub preset: String,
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
    /// Process only 30 s from the middle of the track; outputs are named `<name>.sample.<stem>.<ext>`.
    #[arg(long)]
    pub sample: bool,
    /// Output directory; the current one by default.
    #[arg(long)]
    pub out: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = FormatArg::Wav)]
    pub format: FormatArg,
    #[arg(long, value_enum, default_value_t = DeviceArg::Auto)]
    pub device: DeviceArg,
    #[arg(long, value_enum, default_value_t = PrecisionArg::Auto)]
    pub precision: PrecisionArg,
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

#[derive(Debug, Subcommand)]
pub enum ModelsCommand {
    /// Every runnable model and which precisions are downloaded.
    List {
        /// Also list the models that are not supported yet.
        #[arg(long)]
        all: bool,
    },
    /// Download a model (by id or preset).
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    Wav,
    Flac,
    /// 320 kbps CBR.
    Mp3,
}

impl From<FormatArg> for Format {
    fn from(format: FormatArg) -> Self {
        match format {
            FormatArg::Wav => Self::Wav,
            FormatArg::Flac => Self::Flac,
            FormatArg::Mp3 => Self::Mp3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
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
