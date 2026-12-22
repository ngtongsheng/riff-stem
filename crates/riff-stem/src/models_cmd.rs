//! `models list|pull|rm` (D11).

use std::fs;
use std::io;
use std::path::Path;

use riff_stem_runtime::{
    Cache, Error, Event, ModelEntry, Precision, Registry, UnsupportedModel, default_precision,
    models, probe,
};

use crate::cli::{ModelsCommand, PrecisionArg};
use crate::contract::{
    ErrorInfo, ErrorKind, ModelFileInfo, ModelInfo, ModelsAction, ModelsReport, Status,
};
use crate::exit;

pub fn run(cache: &Cache, command: ModelsCommand, events: &mut dyn FnMut(Event)) -> ModelsReport {
    let action = match command {
        ModelsCommand::List { .. } => ModelsAction::List,
        ModelsCommand::Pull { .. } => ModelsAction::Pull,
        ModelsCommand::Rm { .. } => ModelsAction::Rm,
    };
    let registry = match Registry::embedded() {
        Ok(registry) => registry,
        Err(e) => return failed(action, exit::runtime_error(&e)),
    };
    let done = match command {
        ModelsCommand::List { all } => Ok(report(action, list(cache, &registry, all), None)),
        ModelsCommand::Pull { model, precision } => {
            pull(cache, &registry, &model, precision, events)
        }
        ModelsCommand::Rm { model } => rm(cache, &registry, &model),
    };
    done.unwrap_or_else(|error| failed(action, error))
}

fn pull(
    cache: &Cache,
    registry: &Registry,
    name: &str,
    precision: PrecisionArg,
    events: &mut dyn FnMut(Event),
) -> Result<ModelsReport, ErrorInfo> {
    let model = find(registry, name)?;
    let precision = match precision.precision() {
        Some(precision) => precision,
        None => auto_precision(cache, model)?,
    };
    models::pull(cache, registry, &model.id, precision, events)
        .map_err(|e| exit::runtime_error(&e))?;
    let models = infos(cache, registry, Some(&model.id));
    Ok(report(ModelsAction::Pull, models, None))
}

fn rm(cache: &Cache, registry: &Registry, name: &str) -> Result<ModelsReport, ErrorInfo> {
    let id = &find(registry, name)?.id;
    let removed = count_files(&cache.models().join(id));
    models::rm(cache, registry, id).map_err(|e| match e {
        // Deleting is the only disk access here, so this is not the download failure the runtime assumes.
        Error::Io { .. } => ErrorInfo::new(ErrorKind::InUse, e.to_string()),
        other => exit::runtime_error(&other),
    })?;
    let models = infos(cache, registry, Some(id));
    Ok(report(ModelsAction::Rm, models, Some(removed)))
}

fn find<'a>(registry: &'a Registry, name: &str) -> Result<&'a ModelEntry, ErrorInfo> {
    registry.find(name).map_err(|e| exit::runtime_error(&e))
}

/// The precision `auto` would load here: the device's default, else whatever file the model has (P7).
fn auto_precision(cache: &Cache, model: &ModelEntry) -> Result<Precision, ErrorInfo> {
    let wanted = default_precision(probe(cache).map_err(|e| exit::runtime_error(&e))?.auto);
    if model.files.contains_key(&wanted) {
        return Ok(wanted);
    }
    // The registry rejects a model with no files.
    Ok(model.files.keys().next().copied().unwrap_or(wanted))
}

fn count_files(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(io::Result::ok)
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => count_files(&entry.path()),
            _ => 1,
        })
        .sum()
}

/// The runnable models, followed by the unsupported ones when `all`.
fn list(cache: &Cache, registry: &Registry, all: bool) -> Vec<ModelInfo> {
    let mut models = infos(cache, registry, None);
    if all {
        models.extend(registry.unsupported().iter().map(unsupported_info));
    }
    models
}

fn unsupported_info(model: &UnsupportedModel) -> ModelInfo {
    ModelInfo {
        id: model.id.clone(),
        name: model.name.clone(),
        preset: String::new(),
        arch: model.arch.clone(),
        stems: Vec::new(),
        licence: "unknown".to_owned(),
        source: String::new(),
        status: "unsupported".to_owned(),
        supported: false,
        files: Vec::new(),
    }
}

/// Every runnable model, or only `id`, with what the cache holds of it.
fn infos(cache: &Cache, registry: &Registry, id: Option<&str>) -> Vec<ModelInfo> {
    registry
        .models()
        .iter()
        .zip(models::list(cache, registry))
        .filter(|(model, _)| id.is_none_or(|id| model.id == id))
        .map(|(model, listing)| ModelInfo {
            name: listing.name.unwrap_or_else(|| listing.id.clone()),
            id: listing.id,
            preset: listing.preset.unwrap_or_default(),
            arch: model.arch.clone(),
            stems: model.stems.clone(),
            licence: model.licence.clone(),
            source: model.source.clone(),
            status: listing.status.as_str().replace('-', "_"),
            supported: true,
            files: listing
                .files
                .into_iter()
                .map(|f| ModelFileInfo {
                    precision: f.precision.to_string(),
                    file: model.files[&f.precision].file.clone(),
                    size: f.size,
                    downloaded: f.downloaded,
                })
                .collect(),
        })
        .collect()
}

fn report(action: ModelsAction, models: Vec<ModelInfo>, removed: Option<u64>) -> ModelsReport {
    ModelsReport {
        status: Status::Ok,
        action,
        models,
        removed,
        error: None,
    }
}

fn failed(action: ModelsAction, error: ErrorInfo) -> ModelsReport {
    ModelsReport {
        status: Status::Failed,
        action,
        models: Vec::new(),
        removed: None,
        error: Some(error),
    }
}

/// Terminal text; a failure's message is printed on stderr by the caller.
pub fn human(report: &ModelsReport) -> String {
    let mut lines = Vec::new();
    if let Some(removed) = report.removed {
        lines.push(format!("removed {removed} file(s)"));
    }
    if !report.models.is_empty() {
        lines.extend(table(&report.models));
    }
    lines.join("\n")
}

/// One aligned line per model under a header.
fn table(models: &[ModelInfo]) -> Vec<String> {
    let header = ["ID", "ARCH", "STEMS", "SIZE", "DOWNLOADED", "PRESET"].map(str::to_owned);
    let rows: Vec<[String; 6]> = std::iter::once(header)
        .chain(models.iter().map(row))
        .collect();
    let widths: [usize; 6] =
        std::array::from_fn(|i| rows.iter().map(|row| row[i].len()).max().unwrap_or(0));
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .zip(widths)
                .map(|(cell, width)| format!("{cell:<width$}"))
                .collect();
            cells.join("  ").trim_end().to_owned()
        })
        .collect()
}

/// Sizes and downloaded precisions follow the order of `files`.
fn row(model: &ModelInfo) -> [String; 6] {
    let dash = |text: String| {
        if text.is_empty() {
            "-".to_owned()
        } else {
            text
        }
    };
    let sizes: Vec<String> = model
        .files
        .iter()
        .map(|f| format!("{} MB", f.size >> 20))
        .collect();
    let downloaded: Vec<&str> = model
        .files
        .iter()
        .filter(|f| f.downloaded)
        .map(|f| f.precision.as_str())
        .collect();
    let downloaded = match (model.supported, downloaded.is_empty()) {
        (false, _) => "unsupported".to_owned(),
        (true, true) => "no".to_owned(),
        (true, false) => downloaded.join(","),
    };
    [
        model.id.clone(),
        model.arch.clone(),
        dash(model.stems.join("+")),
        dash(sizes.join(" / ")),
        downloaded,
        dash(model.preset.clone()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreachable_url_is_a_download_failure() {
        let registry = Registry::parse(
            r#"
            [[model]]
            id = "offline"
            arch = "mel-band-roformer"
            preset = "best"
            stems = ["vocals"]
            licence = "MIT"
            source = "test"
            status = "downloaded"
            chunk = { n_fft = 2048, hop = 441, dim_t = 801, num_overlap = 2 }
            [model.files.fp32]
            file = "offline.onnx"
            url = "http://127.0.0.1:1/offline.onnx"
            size = 4
            sha256 = "0000000000000000000000000000000000000000000000000000000000000000"
            vram_per_chunk_mib = 1
            "#,
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path());
        let error = pull(&cache, &registry, "best", PrecisionArg::Fp32, &mut |_| {}).unwrap_err();
        assert_eq!(error.code, 3, "{}", error.message);
    }
}
