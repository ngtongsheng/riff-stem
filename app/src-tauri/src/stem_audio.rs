//! The bytes of one stem of a done song, for the player (D13). The window names a song and a stem, never a path.

use std::fs;

use tauri::State;
use tauri::ipc::Response;

use crate::queue::Queue;
use crate::state::SongId;

/// The FLAC file as it is. Off the window's thread, because it reads a whole file.
#[tauri::command(async)]
pub fn stem_audio(queue: State<'_, Queue>, id: SongId, stem: String) -> Result<Response, String> {
    let file = queue.state().stems_of(id)?.file(&stem)?;
    fs::read(&file)
        .map(Response::new)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))
}
