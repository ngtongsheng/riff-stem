//! `models list|pull|rm` (D11).

use std::fs;
use std::io;
use std::path::Path;

use comfy_table::{ColumnConstraint, Table};
use riff_stem_runtime::{
    Cache, Error, Event, ModelEntry, Precision, Registry, UnsupportedModel, default_precision,
    models, probe,
};

use crate::cli::{ModelsCommand, PrecisionArg};
use crate::contract::{
    ErrorInfo, ErrorKind, ModelFileInfo, ModelInfo, ModelsAction, ModelsReport, Status,
};
use crate::{exit, table};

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
    render(report, None)
}

fn render(report: &ModelsReport, width: Option<u16>) -> String {
    let mut lines = Vec::new();
    if let Some(removed) = report.removed {
        lines.push(format!("removed {removed} file(s)"));
    }
    if !report.models.is_empty() {
        lines.push(listing(&report.models, width));
        if report.action == ModelsAction::List {
            lines.push("\nUse a model: riff-stem separate <INPUT> --model <ID>".to_owned());
        }
    }
    lines.join("\n")
}

/// Presets first, then by architecture, with registry order within a group. Unsupported models follow in
/// their own table: their long ids would otherwise squeeze the columns, which are all empty for them.
fn listing(models: &[ModelInfo], width: Option<u16>) -> String {
    let (mut supported, unsupported): (Vec<&ModelInfo>, Vec<&ModelInfo>) =
        models.iter().partition(|m| m.supported);
    supported.sort_by_key(|m| {
        let arch = if m.preset.is_empty() { &*m.arch } else { "" };
        (m.preset.is_empty(), arch)
    });
    let mut tables = Vec::new();
    if !supported.is_empty() {
        tables.push(supported_table(&supported, width));
    }
    if !unsupported.is_empty() {
        let mut table = table::new(width);
        table.set_header(["UNSUPPORTED ID", "ARCH"]);
        for model in unsupported {
            table.add_row([&model.id, &model.arch]);
        }
        keep_ids_whole(&mut table);
        // Squeezed beside long ids on a narrow terminal, it would wrap one letter to a line.
        if let Some(arch) = table.column_mut(1) {
            arch.set_constraint(ColumnConstraint::ContentWidth);
        }
        tables.push(table::render(table));
    }
    tables.join("\n\n")
}

fn supported_table(models: &[&ModelInfo], width: Option<u16>) -> String {
    const HEADER: [&str; 6] = ["ID", "ARCH", "STEMS", "SIZE", "DOWNLOADED", "PRESET"];
    let rows: Vec<[String; 6]> = models.iter().map(|model| row(model)).collect();
    let mut table = table::new(width);
    table.set_header(HEADER);
    for row in &rows {
        table.add_row(row);
    }
    keep_ids_whole(&mut table);
    // Where each column may wrap, and the room a wrapped piece needs for its separator.
    for (column, separator, extra) in [
        (1, '-', 0),
        (2, ' ', 0),
        (3, '/', 2),
        (4, ' ', 0),
        (5, ' ', 0),
    ] {
        let longest = rows
            .iter()
            .map(|row| row[column].as_str())
            .chain([HEADER[column]])
            .flat_map(|cell| cell.split(separator))
            .map(|piece| piece.trim().len())
            .max()
            .unwrap_or(0);
        table::at_least(&mut table, column, longest + extra);
    }
    if let Some(arch) = table.column_mut(1) {
        arch.set_delimiter('-');
    }
    table::render(table)
}

/// An id broken over two lines cannot be copied.
fn keep_ids_whole(table: &mut Table) {
    if let Some(ids) = table.column_mut(0) {
        ids.set_constraint(ColumnConstraint::ContentWidth);
    }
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
    let sizes: Vec<String> = model.files.iter().map(|f| table::size(f.size)).collect();
    let downloaded: Vec<&str> = model
        .files
        .iter()
        .filter(|f| f.downloaded)
        .map(|f| f.precision.as_str())
        .collect();
    let downloaded = if downloaded.is_empty() {
        "no".to_owned()
    } else {
        downloaded.join(",")
    };
    [
        model.id.clone(),
        model.arch.clone(),
        dash(model.stems.join(" + ")),
        dash(sizes.join(" / ")),
        downloaded,
        dash(model.preset.clone()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, arch: &str, preset: &str, supported: bool) -> ModelInfo {
        ModelInfo {
            id: id.to_owned(),
            name: id.to_owned(),
            preset: preset.to_owned(),
            arch: arch.to_owned(),
            stems: vec!["vocals".to_owned(), "instrumental".to_owned()],
            licence: "unknown".to_owned(),
            source: String::new(),
            status: "downloaded".to_owned(),
            supported,
            files: vec![ModelFileInfo {
                precision: "fp32".to_owned(),
                file: format!("{id}.onnx"),
                size: 66 << 20,
                downloaded: false,
            }],
        }
    }

    #[test]
    fn the_list_keeps_ids_whole_and_puts_presets_first() {
        let models = vec![
            model(
                "model_bs_roformer_ep_317_sdr_12.9755",
                "bs-roformer",
                "",
                false,
            ),
            model("UVR-MDX-NET-Voc_FT", "mdx-net", "", true),
            model("melband-roformer-kim", "mel-band-roformer", "best", true),
            model("UVR-MDX-NET-Inst_HQ_3", "mdx-net", "fast", true),
        ];
        let text = render(&report(ModelsAction::List, models.clone(), None), Some(80));

        let at = |id: &str| {
            let lines: Vec<usize> = text
                .lines()
                .enumerate()
                .filter(|(_, line)| line.split_whitespace().any(|word| word == id))
                .map(|(number, _)| number)
                .collect();
            assert_eq!(lines.len(), 1, "{id}:\n{text}");
            lines[0]
        };
        assert!(at("melband-roformer-kim") < at("UVR-MDX-NET-Inst_HQ_3"));
        assert!(at("UVR-MDX-NET-Inst_HQ_3") < at("UVR-MDX-NET-Voc_FT"));
        assert!(at("UVR-MDX-NET-Voc_FT") < at("model_bs_roformer_ep_317_sdr_12.9755"));
        assert!(text.contains("--model <ID>"), "{text}");
        for word in ["instrumental", "DOWNLOADED", "PRESET"] {
            assert!(text.contains(word), "{word}:\n{text}");
        }
        assert!(
            text.lines().all(|line| line.chars().count() <= 80),
            "{text}"
        );
    }

    #[test]
    fn a_narrow_terminal_does_not_squeeze_the_unsupported_arch() {
        let id = "model_bs_roformer_ep_317_sdr_12.9755";
        let models = vec![model(id, "BS-Roformer", "", false)];
        let text = render(&report(ModelsAction::List, models, None), Some(40));

        assert!(
            text.lines()
                .any(|line| line.contains(id) && line.contains("BS-Roformer")),
            "{text}"
        );
    }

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
