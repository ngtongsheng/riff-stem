//! What the window can ask for. The answers arrive as `state` events; none of these waits for a split.

use std::path::PathBuf;

use sstem_runtime::{Cache, Host, Registry};
use tauri::{AppHandle, Emitter, State};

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

#[tauri::command]
pub fn split(queue: State<'_, Queue>) {
    queue.split();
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
pub fn list_models() -> Result<Vec<CatalogModel>, String> {
    let (cache, registry) = model_store()?;
    let device = catalog::machine_device(&cache);
    Ok(catalog::list(&cache, &registry, device))
}

/// Returns at once; `model-download` events tell how it goes.
#[tauri::command]
pub fn download_model(
    app: AppHandle,
    downloads: State<'_, Downloads>,
    id: String,
) -> Result<(), String> {
    let (cache, registry) = model_store()?;
    registry.get(&id).map_err(|e| e.to_string())?;
    let model = id.clone();
    downloads
        .start(
            id,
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
    queue: State<'_, Queue>,
    downloads: State<'_, Downloads>,
    id: String,
) -> Result<(), String> {
    let (cache, registry) = model_store()?;
    catalog::remove(&cache, &registry, &queue, &downloads, &id)
}

fn model_store() -> Result<(Cache, Registry), String> {
    let cache = Cache::from_env().map_err(|e| e.to_string())?;
    let registry = Registry::embedded().map_err(|e| e.to_string())?;
    Ok((cache, registry))
}

#[tauri::command]
pub fn set_save_to(queue: State<'_, Queue>, folder: PathBuf) -> Result<(), String> {
    queue.set_save_to(folder)
}
