//! Saving a done song's stems, each as it is or all mixed into one file (P6, D14). The split files are only read.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use sstem_batch::FormatChoice;
use sstem_core::audio::{self, Format, Pcm};
use sstem_runtime::{Cache, Ffmpeg, find_ffmpeg};
use tauri::State;
use tauri::ipc::Channel;

use crate::model_download::Downloads;
use crate::queue::Queue;
use crate::state::{AppState, SongId, SongState};
use crate::stem_audio::stem_file;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportKind {
    /// A file for each stem.
    Separate,
    /// One file of all of them.
    Mix,
}

/// What the Export popup was last saved with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportChoice {
    pub kind: ExportKind,
    pub format: FormatChoice,
}

impl Default for ExportChoice {
    fn default() -> Self {
        Self {
            kind: ExportKind::Separate,
            format: FormatChoice::Wav,
        }
    }
}

/// One export at a time: two would write the same `.part` file.
static TURN: Mutex<()> = Mutex::new(());

/// Ends when the files are written. `gains` go by the index of the song's stems and count only for a mix.
/// `on_progress` gets 0 to 1, `None` while the length is unknown.
#[tauri::command]
pub async fn export_song(
    queue: State<'_, Queue>,
    downloads: State<'_, Downloads>,
    id: SongId,
    choice: ExportChoice,
    destination: PathBuf,
    gains: Vec<f32>,
    on_progress: Channel<Option<f64>>,
) -> Result<(), String> {
    let export = Export::new(&queue.state(), id, choice, destination, &gains)?;
    queue.set_export_choice(choice);
    let downloads = downloads.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let send = |progress| {
            // Fails only once the window is gone.
            let _ = on_progress.send(progress);
        };
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        if choice.format == FormatChoice::M4a {
            fetch_ffmpeg(&downloads, &send)?;
        }
        export.run(&mut |progress| send(Some(progress)))
    })
    .await
    .map_err(|e| format!("the export stopped: {e}"))?
}

/// M4A needs ffmpeg. When it has to be fetched, that takes its turn with the other downloads.
fn fetch_ffmpeg(downloads: &Downloads, progress: &dyn Fn(Option<f64>)) -> Result<(), String> {
    let cache = Cache::from_env().map_err(|e| e.to_string())?;
    let _turn = matches!(find_ffmpeg(&cache), Ffmpeg::Download(_))
        .then(|| downloads.turn(|| progress(None)));
    audio::prepare_write(Format::M4a, Some(&cache), &mut |_| progress(None))
        .map_err(|e| e.to_string())
}

/// One export of a done song.
#[derive(Debug)]
pub struct Export {
    stems: Vec<Stem>,
    /// The name of the song's folder, which every file name starts with (D7).
    base: OsString,
    destination: PathBuf,
    choice: ExportChoice,
}

#[derive(Debug)]
struct Stem {
    name: String,
    /// The split FLAC.
    file: PathBuf,
    gain: f32,
}

impl Export {
    pub fn new(
        state: &AppState,
        id: SongId,
        choice: ExportChoice,
        destination: PathBuf,
        gains: &[f32],
    ) -> Result<Self, String> {
        let song = state
            .songs
            .iter()
            .find(|song| song.id == id)
            .ok_or("the song is not in the queue")?;
        let SongState::Done(done) = &song.state else {
            return Err(format!("{} is not split yet", song.name));
        };
        if !destination.is_absolute() {
            return Err(format!(
                "{} is not a full folder path",
                destination.display()
            ));
        }
        if gains.len() != done.stems.len() || !gains.iter().all(|gain| (0.0..=1.0).contains(gain)) {
            return Err(format!("{} got volumes that do not fit it", song.name));
        }
        if choice.kind == ExportKind::Mix && gains.iter().all(|gain| *gain == 0.0) {
            return Err("every stem is silent, so there is nothing to mix".to_owned());
        }
        let stems = done
            .stems
            .iter()
            .zip(gains)
            .map(|(name, &gain)| {
                Ok(Stem {
                    name: name.clone(),
                    file: stem_file(state, id, name)?,
                    gain,
                })
            })
            .collect::<Result<_, String>>()?;
        let base = Path::new(&done.folder)
            .file_name()
            .ok_or_else(|| format!("{} has no folder", song.name))?
            .to_os_string();
        Ok(Self {
            stems,
            base,
            destination,
            choice,
        })
    }

    pub fn run(&self, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
        fs::create_dir_all(&self.destination)
            .map_err(|e| format!("cannot use {}: {e}", self.destination.display()))?;
        match self.choice.kind {
            ExportKind::Separate => self.separate(progress),
            ExportKind::Mix => self.mix(progress),
        }
    }

    /// Each stem at its own level (D14).
    fn separate(&self, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
        // A read and a write for each stem.
        let steps = (2 * self.stems.len()) as f64;
        for (at, stem) in self.stems.iter().enumerate() {
            let target = self.target(&stem.name);
            // A split FLAC asked to be saved over itself is saved already.
            if !same_file(&target, &stem.file) {
                self.spare_other_split(&target)?;
                let pcm = read(&stem.file)?;
                progress((2 * at + 1) as f64 / steps);
                self.write(&target, &pcm)?;
            }
            progress((2 * at + 2) as f64 / steps);
        }
        Ok(())
    }

    fn mix(&self, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
        let heard: Vec<&Stem> = self.stems.iter().filter(|stem| stem.gain > 0.0).collect();
        // A read for each stem and one write.
        let steps = (heard.len() + 1) as f64;
        let mut mix = Pcm {
            channels: [Vec::new(), Vec::new()],
        };
        for (at, stem) in heard.iter().enumerate() {
            let pcm = read(&stem.file)?;
            for (sum, channel) in mix.channels.iter_mut().zip(&pcm.channels) {
                sum.resize(sum.len().max(channel.len()), 0.0);
                for (total, sample) in sum.iter_mut().zip(channel) {
                    *total += sample * stem.gain;
                }
            }
            progress((at + 1) as f64 / steps);
        }
        self.write(&self.target("mix"), &mix)?;
        progress(1.0);
        Ok(())
    }

    /// `<destination>/<base>.<part>.<extension>`.
    fn target(&self, part: &str) -> PathBuf {
        let mut name = self.base.clone();
        let extension = Format::from(self.choice.format).extension();
        name.push(format!(".{part}.{extension}"));
        self.destination.join(name)
    }

    /// Another folder can hold the split of a song of the same name, whose FLACs are not to be replaced.
    fn spare_other_split(&self, target: &Path) -> Result<(), String> {
        let mut sidecar = self.base.clone();
        sidecar.push(".sstem.json");
        if self.choice.format == FormatChoice::Flac
            && target.is_file()
            && self.destination.join(sidecar).is_file()
        {
            return Err(format!(
                "{} is a stem of another split, so it is not replaced",
                target.display()
            ));
        }
        Ok(())
    }

    fn write(&self, target: &Path, pcm: &Pcm) -> Result<(), String> {
        let format = self.choice.format.into();
        audio::write_with(target, pcm, format, None, &mut |_| {}).map_err(|e| e.to_string())
    }
}

fn read(file: &Path) -> Result<Pcm, String> {
    audio::load_path(file).map_err(|e| e.to_string())
}

/// Whether both paths lead to one file that is there.
fn same_file(one: &Path, other: &Path) -> bool {
    matches!(
        (fs::canonicalize(one), fs::canonicalize(other)),
        (Ok(one), Ok(other)) if one == other
    )
}
