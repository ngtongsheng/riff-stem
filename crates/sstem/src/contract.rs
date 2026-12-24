//! Every object the CLI prints (D3): the stdout reports and the stderr events. Nothing else builds JSON.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::Serialize;
use serde_json::{Value, json};

use crate::exit;

/// Contract semver, independent of the crate version (P12). Bump it with every fixture change.
pub const SCHEMA_VERSION: &str = "1.2.0";

/// The one object a run prints on stdout.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Report {
    /// Contract version (semver). A major bump means a breaking change.
    pub schema_version: String,
    #[serde(flatten)]
    pub body: Body,
}

impl Report {
    pub fn new(body: Body) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_owned(),
            body,
        }
    }
}

/// `command` names the command that ran; `error` is a run that failed before or outside one (bad flags, an
/// internal error).
#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Body {
    Separate(SeparateReport),
    Models(ModelsReport),
    Doctor(DoctorReport),
    Describe(DescribeReport),
    Cache(CacheReport),
    Error(ErrorReport),
}

impl Body {
    /// The whole-command failure, if any; per-input failures of `separate` live in its results.
    pub fn error(&self) -> Option<&ErrorInfo> {
        match self {
            Self::Separate(_) | Self::Describe(_) => None,
            Self::Models(r) => r.error.as_ref(),
            Self::Doctor(r) => r.error.as_ref(),
            Self::Cache(r) => r.error.as_ref(),
            Self::Error(r) => Some(&r.error),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    /// Some inputs of a batch failed (exit 7).
    Partial,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InputStatus {
    Ok,
    Failed,
}

/// What went wrong, as a class an agent can branch on. `code` is the exit code it maps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Bad flags, a missing or unreadable input, an unknown model or stem.
    Input,
    Download,
    /// The requested `--device` cannot be used; `auto` would have fallen back.
    DeviceForced,
    OutOfMemory,
    /// yt-dlp could not read the URL.
    Source,
    /// An output file could not be written.
    Output,
    Cancelled,
    /// A cache file is held by another run.
    InUse,
    /// A bug or an unexpected system error.
    Internal,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ErrorInfo {
    pub code: u8,
    pub kind: ErrorKind,
    pub message: String,
}

impl ErrorInfo {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            code: exit::code(kind),
            kind,
            message: message.into(),
        }
    }
}

/// `separate`: one result per input, in input order (P32).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SeparateReport {
    /// `ok` when every input succeeded, `failed` when none did, else `partial`.
    pub status: Status,
    pub results: Vec<InputResult>,
}

impl SeparateReport {
    pub fn new(results: Vec<InputResult>) -> Self {
        let ok = results
            .iter()
            .filter(|r| r.status == InputStatus::Ok)
            .count();
        let status = match ok {
            n if n == results.len() => Status::Ok,
            0 => Status::Failed,
            _ => Status::Partial,
        };
        Self { status, results }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct InputResult {
    /// The input as given: a path, a URL or `-` for stdin.
    pub input: String,
    pub status: InputStatus,
    /// The stems were already on disk with a matching sidecar; nothing ran (P14).
    pub cached: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// `cuda`, `coreml` or `cpu`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// `fp32` or `fp16`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precision: Option<String>,
    pub stems: Vec<StemFile>,
    /// The `<base>.sstem.json` file that makes reruns skip (P14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidecar: Option<String>,
    /// Present for URL inputs (P19).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct StemFile {
    /// The model's stem name, such as `vocals`.
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct SourceInfo {
    pub url: String,
    pub title: String,
    /// Seconds; absent for live streams.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModelsAction {
    List,
    Pull,
    Rm,
}

/// `models list|pull|rm`: `list` shows every runnable model (`--all` adds the unsupported ones), `pull` and `rm`
/// the one they changed.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ModelsReport {
    pub status: Status,
    pub action: ModelsAction,
    pub models: Vec<ModelInfo>,
    /// `rm` only: files it deleted; 0 when nothing was downloaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ModelInfo {
    pub id: String,
    /// Display name; the id when the model has none.
    pub name: String,
    /// Empty when no preset points at the model.
    pub preset: String,
    pub arch: String,
    pub stems: Vec<String>,
    pub licence: String,
    pub source: String,
    /// How far the model has been checked: `downloaded` up to `quality_evaluated`, or `unsupported`.
    pub status: String,
    /// False for a model this version cannot run; it then has no stems and no files.
    pub supported: bool,
    pub files: Vec<ModelFileInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ModelFileInfo {
    /// `fp32` or `fp16`.
    pub precision: String,
    pub file: String,
    /// Bytes.
    pub size: u64,
    pub downloaded: bool,
}

/// `doctor`: what `auto` would use here and what it would still download (D12).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DoctorReport {
    pub status: Status,
    /// The NVIDIA driver's report; null when there is none (see `gpu_error`).
    pub gpu: Option<GpuInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_error: Option<String>,
    /// The device `auto` tries first: `cuda`, `coreml` or `cpu`.
    pub auto: String,
    pub downloads: Vec<PendingDownload>,
    pub cache: CacheUsage,
    pub tools: ToolsInfo,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct GpuInfo {
    pub driver: String,
    pub cuda_version: String,
    pub gpus: Vec<GpuDevice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct GpuDevice {
    pub name: String,
    pub memory_total_mib: u64,
    pub memory_free_mib: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PendingDownload {
    pub what: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct CacheUsage {
    pub root: String,
    /// Bytes on disk under `root`.
    pub bytes: u64,
}

/// Paths of the external tools (yt-dlp and deno for URLs, ffmpeg); absent when not found.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ToolsInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yt_dlp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deno: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ffmpeg: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CacheAction {
    Dir,
    Clear,
}

/// `cache dir|clear` (D13).
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct CacheReport {
    pub status: Status,
    pub action: CacheAction,
    pub root: String,
    /// `clear` only: bytes of the files it deleted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_freed: Option<u64>,
    /// `clear` only: paths it could not delete (another run holds them).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub failed_paths: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorInfo>,
}

/// `describe`: this contract as JSON Schema plus the exit codes.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DescribeReport {
    pub status: Status,
    /// JSON Schema (draft 2020-12). Stdout objects match `$defs.Report`, stderr lines `$defs.Event`.
    pub schema: Value,
    pub exit_codes: Vec<ExitCodeInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ExitCodeInfo {
    pub code: u8,
    pub meaning: String,
}

/// A run that failed before or outside a command.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct ErrorReport {
    /// Always `failed`.
    pub status: Status,
    pub error: ErrorInfo,
}

impl ErrorReport {
    pub fn new(error: ErrorInfo) -> Self {
        Self {
            status: Status::Failed,
            error,
        }
    }
}

/// One NDJSON line on stderr (D6). `input` is an index into `results`.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Download {
        what: String,
        /// Bytes so far.
        done: u64,
        total: u64,
    },
    /// A downloaded model is converted to ONNX on this machine: sent once at the start and once when `done`.
    Convert {
        what: String,
        done: bool,
    },
    /// Another run holds the device; this one waits at `position`.
    Queued {
        position: usize,
    },
    /// A device failed and the run moved on to the next one.
    Fallback {
        from: String,
        to: String,
        reason: String,
    },
    Progress {
        input: usize,
        /// 0.0 to 1.0.
        fraction: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        eta_seconds: Option<f64>,
    },
    Done {
        input: usize,
        status: InputStatus,
    },
}

impl From<sstem_runtime::SourceMeta> for SourceInfo {
    fn from(meta: sstem_runtime::SourceMeta) -> Self {
        Self {
            url: meta.url,
            title: meta.title,
            duration: meta.duration,
        }
    }
}

impl From<sstem_runtime::Event> for Event {
    fn from(event: sstem_runtime::Event) -> Self {
        use sstem_runtime::Event as E;
        match event {
            E::Download { what, done, total } => Self::Download { what, done, total },
            E::Convert { what, done } => Self::Convert { what, done },
            E::Queued { position } => Self::Queued { position },
            E::Fallback { from, to, reason } => Self::Fallback { from, to, reason },
        }
    }
}

/// The JSON Schema `describe` prints: every stdout report and every event.
pub fn schema() -> Value {
    let mut generator = SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator();
    let report = generator.subschema_for::<Report>();
    let event = generator.subschema_for::<Event>();
    json!({
        "$schema": generator.settings().meta_schema,
        "title": "sstem agent contract",
        "description": "Stdout carries one Report per run; stderr carries NDJSON lines, each an Event.",
        "anyOf": [report, event],
        "$defs": generator.take_definitions(true),
    })
}
