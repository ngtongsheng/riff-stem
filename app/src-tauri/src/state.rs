//! What the window draws: the whole state goes out on every change.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::export::ExportChoice;
use crate::split_settings::SplitSettings;

pub type SongId = u32;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub songs: Vec<Song>,
    /// Whether a run is on. A song waiting for its turn, or for another program to free the GPU, is Ready.
    pub running: bool,
    pub split: SplitSettings,
    /// Preset or id of the model of the last run.
    pub last_model: String,
    pub save_to: String,
    /// What the Export popup was last saved with.
    pub export: ExportChoice,
    /// Why the current or last run uses the CPU although a GPU was asked for.
    pub cpu_fallback: Option<String>,
    /// Why `app.json` could not be read or written.
    pub settings_notice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Song {
    pub id: SongId,
    /// The file name without extension; for a link its title, or the link until the title is known.
    pub name: String,
    #[serde(flatten)]
    pub state: SongState,
}

/// Progress is a fraction from 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum SongState {
    Ready,
    /// Fetching the song, the model or the runtime, or converting a model. `None` when the size is unknown.
    Downloading {
        progress: Option<f64>,
    },
    Splitting {
        progress: f64,
    },
    Done(Stems),
    Failed {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stems {
    /// Id of the model the song was split with.
    pub model: String,
    pub folder: String,
    /// The model's stem names, in its order.
    pub stems: Vec<String>,
}

impl AppState {
    /// The stems of song `id`, when it is split.
    pub fn stems_of(&self, id: SongId) -> Result<&Stems, String> {
        let song = self
            .songs
            .iter()
            .find(|song| song.id == id)
            .ok_or("the song is not in the queue")?;
        match &song.state {
            SongState::Done(stems) => Ok(stems),
            _ => Err(format!("{} is not split yet", song.name)),
        }
    }

    /// A state that holds songs named "Song", with the ids 1, 2 and so on.
    #[cfg(test)]
    pub fn of_songs(states: impl IntoIterator<Item = SongState>) -> Self {
        Self {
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
            save_to: r"C:\Users\Me\Music\Stems".to_owned(),
            export: ExportChoice::default(),
            cpu_fallback: None,
            settings_notice: None,
        }
    }
}

impl Stems {
    /// The name of the song's folder, which the name of every file in it starts with (D7).
    pub fn base(&self) -> Result<&OsStr, String> {
        Path::new(&self.folder)
            .file_name()
            .ok_or_else(|| format!("{} is not a song's folder", self.folder))
    }

    /// `<folder>/<folder name>.<stem>.flac` (D7).
    pub fn file(&self, stem: &str) -> Result<PathBuf, String> {
        if !self.stems.iter().any(|name| name == stem) {
            return Err(format!("the song has no {stem} stem"));
        }
        let mut file = self.base()?.to_os_string();
        file.push(format!(".{stem}.flac"));
        Ok(Path::new(&self.folder).join(file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview_fixture::assert_preview;

    fn example() -> AppState {
        let states = [
            (
                "Midnight Drive",
                SongState::Done(Stems {
                    model: "melband-roformer-kim".to_owned(),
                    folder: r"C:\Users\Me\Music\Stems\Midnight Drive".to_owned(),
                    stems: vec!["vocals".to_owned(), "instrumental".to_owned()],
                }),
            ),
            ("Paper Lanterns", SongState::Splitting { progress: 0.42 }),
            (
                "Harbour Lights",
                SongState::Downloading {
                    progress: Some(0.25),
                },
            ),
            (
                "https://example.com/watch?v=1",
                SongState::Downloading { progress: None },
            ),
            (
                "Broken Tape",
                SongState::Failed {
                    reason: "cannot read Broken Tape.mp3".to_owned(),
                },
            ),
            ("Slow Train", SongState::Ready),
        ];
        AppState {
            songs: (1..)
                .zip(states)
                .map(|(id, (name, state))| Song {
                    id,
                    name: name.to_owned(),
                    state,
                })
                .collect(),
            running: true,
            cpu_fallback: Some("CUDA is not available: no NVIDIA driver".to_owned()),
            ..AppState::of_songs([])
        }
    }

    #[test]
    fn the_preview_state_has_the_shape_the_window_gets() {
        assert_preview("state.json", &example());
    }

    fn split_and_ready() -> AppState {
        let folder = Path::new("Stems").join("Song (2).sample");
        AppState::of_songs([
            SongState::Done(Stems {
                model: "model".to_owned(),
                folder: folder.display().to_string(),
                stems: vec!["vocals".to_owned(), "instrumental".to_owned()],
            }),
            SongState::Ready,
        ])
    }

    #[test]
    fn a_stem_is_the_file_named_after_the_song_folder() {
        let state = split_and_ready();
        assert_eq!(
            state.stems_of(1).unwrap().file("vocals").unwrap(),
            Path::new("Stems")
                .join("Song (2).sample")
                .join("Song (2).sample.vocals.flac")
        );
    }

    #[test]
    fn an_unknown_song_or_stem_is_refused() {
        let state = split_and_ready();
        for id in [2, 3] {
            assert!(state.stems_of(id).is_err(), "{id}");
        }
        for stem in ["drums", "../vocals", ""] {
            assert!(state.stems_of(1).unwrap().file(stem).is_err(), "{stem}");
        }
    }
}
