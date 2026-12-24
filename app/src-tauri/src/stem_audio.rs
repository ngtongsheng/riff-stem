//! The bytes of one stem of a done song, for the player (D13). The window names a song and a stem, never a path.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::State;
use tauri::ipc::Response;

use crate::queue::Queue;
use crate::state::{AppState, SongId, SongState};

/// The FLAC file as it is. Off the window's thread, because it reads a whole file.
#[tauri::command(async)]
pub fn stem_audio(queue: State<'_, Queue>, id: SongId, stem: String) -> Result<Response, String> {
    let file = stem_file(&queue.state(), id, &stem)?;
    fs::read(&file)
        .map(Response::new)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))
}

/// `<folder>/<folder name>.<stem>.flac` (D7).
pub fn stem_file(state: &AppState, id: SongId, stem: &str) -> Result<PathBuf, String> {
    let song = state
        .songs
        .iter()
        .find(|song| song.id == id)
        .ok_or("the song is not in the queue")?;
    let SongState::Done(done) = &song.state else {
        return Err(format!("{} is not split yet", song.name));
    };
    if !done.stems.iter().any(|name| name == stem) {
        return Err(format!("{} has no {stem} stem", song.name));
    }
    let folder = Path::new(&done.folder);
    let mut file = folder
        .file_name()
        .ok_or_else(|| format!("{} has no folder", song.name))?
        .to_os_string();
    file.push(format!(".{stem}.flac"));
    Ok(folder.join(file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split_settings::SplitSettings;
    use crate::state::{Song, Stems};

    fn queue_of(states: Vec<SongState>) -> AppState {
        AppState {
            songs: (1..)
                .zip(states)
                .map(|(id, state)| Song {
                    id,
                    name: "Song".to_owned(),
                    state,
                })
                .collect(),
            running: false,
            split: SplitSettings::default(),
            last_model: "best".to_owned(),
            save_to: "Stems".to_owned(),
            export: Default::default(),
            cpu_fallback: None,
            settings_notice: None,
        }
    }

    fn done() -> AppState {
        queue_of(vec![
            SongState::Done(Stems {
                model: "model".to_owned(),
                folder: Path::new("Stems")
                    .join("Song (2).sample")
                    .display()
                    .to_string(),
                stems: vec!["vocals".to_owned(), "instrumental".to_owned()],
            }),
            SongState::Ready,
        ])
    }

    #[test]
    fn a_stem_is_the_file_named_after_the_song_folder() {
        assert_eq!(
            stem_file(&done(), 1, "vocals").unwrap(),
            Path::new("Stems")
                .join("Song (2).sample")
                .join("Song (2).sample.vocals.flac")
        );
    }

    #[test]
    fn an_unknown_song_or_stem_is_refused() {
        for (id, stem) in [
            (3, "vocals"),
            (2, "vocals"),
            (1, "drums"),
            (1, "../vocals"),
            (1, ""),
        ] {
            assert!(stem_file(&done(), id, stem).is_err(), "{id} {stem}");
        }
    }
}
