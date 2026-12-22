//! `models list|pull|rm` (D11).

use std::fs;
use std::io;
use std::path::Path;

use riff_stem_runtime::{
    Cache, Error, Event, ModelEntry, Precision, Registry, default_precision, models, probe,
};

use crate::cli::{ModelsCommand, PrecisionArg};
use crate::contract::{
    ErrorInfo, ErrorKind, ModelFileInfo, ModelInfo, ModelsAction, ModelsReport, Status,
};
use crate::exit;

pub fn run(cache: &Cache, command: ModelsCommand, events: &mut dyn FnMut(Event)) -> ModelsReport {
    let action = match command {
        ModelsCommand::List => ModelsAction::List,
        ModelsCommand::Pull { .. } => ModelsAction::Pull,
        ModelsCommand::Rm { .. } => ModelsAction::Rm,
    };
    let registry = match Registry::embedded() {
        Ok(registry) => registry,
        Err(e) => return failed(action, exit::runtime_error(&e)),
    };
    let done = match command {
        ModelsCommand::List => Ok(report(action, infos(cache, &registry, None), None)),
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
    registry
        .get(name)
        .or_else(|_| registry.by_preset(name))
        .map_err(|e| exit::runtime_error(&e))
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

/// Every registry model, or only `id`, with what the cache holds of it.
fn infos(cache: &Cache, registry: &Registry, id: Option<&str>) -> Vec<ModelInfo> {
    registry
        .models()
        .iter()
        .zip(models::list(cache, registry))
        .filter(|(model, _)| id.is_none_or(|id| model.id == id))
        .map(|(model, listing)| ModelInfo {
            id: listing.id,
            preset: listing.preset.unwrap_or_default(),
            arch: model.arch.clone(),
            stems: model.stems.clone(),
            licence: model.licence.clone(),
            source: model.source.clone(),
            status: listing.status.as_str().replace('-', "_"),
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
    for model in &report.models {
        lines.push(format!(
            "{} ({}): {}, {}, {}",
            model.id,
            model.preset,
            model.stems.join("+"),
            model.licence,
            model.status
        ));
        for file in &model.files {
            lines.push(format!(
                "  {}  {:>5} MB  {}",
                file.precision,
                file.size >> 20,
                if file.downloaded {
                    "downloaded"
                } else {
                    "not downloaded"
                }
            ));
        }
    }
    lines.join("\n")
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
