//! The model cache: what the registry lists, what is on disk, and pulling or removing files.

use std::fs;
use std::path::PathBuf;

use crate::registry::{ChunkParams, ModelEntry, ModelFile, Precision, Registry, Status};
use crate::{Cache, Error, Event, Result, convert, download};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileListing {
    pub precision: Precision,
    pub size: u64,
    pub downloaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelListing {
    pub id: String,
    pub name: Option<String>,
    pub preset: Option<String>,
    pub status: Status,
    pub files: Vec<FileListing>,
}

/// Every registry model with the precisions present in the cache.
pub fn list(cache: &Cache, registry: &Registry) -> Vec<ModelListing> {
    registry
        .models()
        .iter()
        .map(|m| ModelListing {
            id: m.id.clone(),
            name: m.name.clone(),
            preset: m.preset.clone(),
            status: m.status,
            files: m
                .files
                .iter()
                .map(|(&precision, f)| FileListing {
                    precision,
                    size: f.size,
                    downloaded: is_present(cache, m, f),
                })
                .collect(),
        })
        .collect()
}

/// Downloads one precision of a model (a no-op when it is already cached and valid) and returns its path. A VR model
/// is then converted, and the path is its ONNX file (D6).
pub fn pull(
    cache: &Cache,
    registry: &Registry,
    id: &str,
    precision: Precision,
    events: &mut dyn FnMut(Event),
) -> Result<PathBuf> {
    let model = registry.get(id)?;
    let file = model_file(model, precision)?;
    let what = format!("{id} {precision}");
    let fetched = fetched_path(cache, model, file);
    let ChunkParams::Vr(chunk) = &model.chunk else {
        return download(&file.url, &fetched, &file.sha256, file.size, &what, events);
    };
    if is_present(cache, model, file) {
        return Ok(file_path(cache, model, file));
    }
    let checkpoint = download(&file.url, &fetched, &file.sha256, file.size, &what, events)?;
    convert::to_onnx(cache, &checkpoint, &file.sha256, chunk, &what, events)
}

/// Deletes the model's cache directory, partial downloads included. Not an error when nothing is cached.
pub fn rm(cache: &Cache, registry: &Registry, id: &str) -> Result<()> {
    let model = registry.get(id)?;
    let dir = cache.models().join(&model.id);
    match fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io(&dir, e)),
    }
}

/// Where a downloaded file lives; `None` when the model or precision is unknown or not downloaded.
pub fn path(cache: &Cache, registry: &Registry, id: &str, precision: Precision) -> Option<PathBuf> {
    let model = registry.get(id).ok()?;
    let file = model.files.get(&precision)?;
    is_present(cache, model, file).then(|| file_path(cache, model, file))
}

fn model_file(model: &ModelEntry, precision: Precision) -> Result<&ModelFile> {
    model
        .files
        .get(&precision)
        .ok_or_else(|| Error::NoPrecision {
            id: model.id.clone(),
            precision: precision.to_string(),
        })
}

/// Where the download lands.
fn fetched_path(cache: &Cache, model: &ModelEntry, file: &ModelFile) -> PathBuf {
    cache.models().join(&model.id).join(&file.file)
}

/// The file the engine loads.
fn file_path(cache: &Cache, model: &ModelEntry, file: &ModelFile) -> PathBuf {
    let fetched = fetched_path(cache, model, file);
    match model.chunk {
        ChunkParams::Vr(_) => convert::onnx_path(&fetched),
        ChunkParams::Roformer(_) | ChunkParams::Mdx(_) => fetched,
    }
}

/// Size check only: files reach their final name by atomic rename after the hash is verified (P16). A converted
/// file must also match its stamp.
fn is_present(cache: &Cache, model: &ModelEntry, file: &ModelFile) -> bool {
    let path = file_path(cache, model, file);
    match model.chunk {
        ChunkParams::Vr(_) => convert::is_current(&path, &file.sha256),
        ChunkParams::Roformer(_) | ChunkParams::Mdx(_) => {
            fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == file.size)
        }
    }
}
