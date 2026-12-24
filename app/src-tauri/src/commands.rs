//! What the window can ask for. The answers arrive as `state` events; none of these waits for a split.

use std::path::PathBuf;

use tauri::State;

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

#[tauri::command]
pub fn set_save_to(queue: State<'_, Queue>, folder: PathBuf) -> Result<(), String> {
    queue.set_save_to(folder)
}
