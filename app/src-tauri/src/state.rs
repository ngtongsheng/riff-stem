//! What the window draws: the whole state goes out on every change.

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
            split: SplitSettings::default(),
            last_model: "best".to_owned(),
            save_to: r"C:\Users\Me\Music\Stems".to_owned(),
            export: ExportChoice::default(),
            cpu_fallback: Some("CUDA is not available: no NVIDIA driver".to_owned()),
            settings_notice: None,
        }
    }

    #[test]
    fn the_preview_state_has_the_shape_the_window_gets() {
        assert_preview("state.json", &example());
    }
}
