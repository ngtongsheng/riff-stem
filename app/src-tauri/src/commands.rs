//! What the window can ask for. The answers arrive as `state` events; none of these waits for a split.

use std::path::PathBuf;

use sstem_runtime::{Host, Registry};
use tauri::{AppHandle, Emitter, State};

use crate::cache_folder::CacheFolder;
use crate::cache_use::{CacheGate, CacheUse};
use crate::catalog::{self, CatalogModel};
use crate::model_download::Downloads;
use crate::queue::Queue;
use crate::song_source;
use crate::split_settings::SplitSettings;
use crate::state::{AppState, SongId};

#[tauri::command]
pub fn get_state(queue: State<'_, Queue>) -> AppState {
    queue.state()
}

/// Returns one line for each path or link that is not a song; the others are added. Off the window's thread, because
/// a folder can take a while to read.
#[tauri::command(async)]
pub fn add_songs(queue: State<'_, Queue>, paths: Vec<PathBuf>, links: Vec<String>) -> Vec<String> {
    let (songs, problems) = song_source::collect(&paths, &links);
    queue.add(songs);
    problems
}

#[tauri::command]
pub fn remove_song(queue: State<'_, Queue>, id: SongId) {
    queue.remove(id);
}

/// Refused while the cache is being cleared.
#[tauri::command]
pub fn split(queue: State<'_, Queue>, gate: State<'_, CacheGate>) -> Result<(), String> {
    queue.split(gate.enter(CacheUse::Split)?);
    Ok(())
}

#[tauri::command]
pub fn cancel_all(queue: State<'_, Queue>) {
    queue.cancel_all();
}

#[tauri::command]
pub fn mark_song_ready(queue: State<'_, Queue>, id: SongId) {
    queue.mark_ready(id);
}

#[tauri::command]
pub fn set_split_settings(queue: State<'_, Queue>, settings: SplitSettings) -> Result<(), String> {
    queue.set_split_settings(settings)
}

/// Off the window's thread, because the first call asks the GPU driver.
#[tauri::command(async)]
pub fn list_models(folder: State<'_, CacheFolder>) -> Result<Vec<CatalogModel>, String> {
    let cache = folder.cache();
    let device = catalog::machine_device(cache);
    Ok(catalog::list(cache, &registry()?, device))
}

/// Returns at once; `model-download` events tell how it goes.
#[tauri::command]
pub fn download_model(
    app: AppHandle,
    folder: State<'_, CacheFolder>,
    gate: State<'_, CacheGate>,
    downloads: State<'_, Downloads>,
    id: String,
) -> Result<(), String> {
    registry()?.get(&id).map_err(|e| e.to_string())?;
    let in_use = gate.enter(CacheUse::Download)?;
    let cache = folder.cache().clone();
    let model = id.clone();
    downloads
        .start(
            id,
            in_use,
            // The same fetch as `sstem models pull`.
            move |events| {
                Host::detect()
                    .and_then(|host| host.pull(&cache, &model, None, events))
                    .map_err(|e| e.to_string())
            },
            move |download| {
                // Fails only once the window is gone.
                let _ = app.emit("model-download", download);
            },
        )
        .map_err(|e| e.to_string())
}

/// On the window's thread like the commands that select a model and start a run, so neither can slip in between the
/// check and the delete.
#[tauri::command]
pub fn remove_model(
    folder: State<'_, CacheFolder>,
    gate: State<'_, CacheGate>,
    queue: State<'_, Queue>,
    downloads: State<'_, Downloads>,
    id: String,
) -> Result<(), String> {
    let _in_use = gate.enter(CacheUse::Removal)?;
    catalog::remove(folder.cache(), &registry()?, &queue, &downloads, &id)
}

fn registry() -> Result<Registry, String> {
    Registry::embedded().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_save_to(queue: State<'_, Queue>, folder: PathBuf) -> Result<(), String> {
    queue.set_save_to(folder)
}
