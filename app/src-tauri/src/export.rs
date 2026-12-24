//! Saving a done song's stems, each as it is or all mixed into one file (P6, D14). The split files are only read.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sstem_batch::FormatChoice;
use sstem_core::CancellationToken;
use sstem_core::audio::{self, Format, Pcm};
use sstem_runtime::{Cache, Ffmpeg, find_ffmpeg};
use tauri::State;
use tauri::ipc::Channel;

use crate::cache_folder::CacheFolder;
use crate::cache_use::{CacheGate, CacheUse};
use crate::export_turns::ExportTurns;
use crate::model_download::Downloads;
use crate::queue::Queue;
use crate::state::{AppState, SongId};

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

/// What the window asks to save.
#[derive(Debug, Deserialize)]
pub struct ExportRequest {
    id: SongId,
    choice: ExportChoice,
    destination: PathBuf,
    /// By the index of the song's stems; they count only for a mix.
    gains: Vec<f32>,
}

/// Ends when the files are written. `on_progress` gets 0 to 1, `None` while the length is unknown.
#[tauri::command]
pub async fn export_song(
    queue: State<'_, Queue>,
    folder: State<'_, CacheFolder>,
    gate: State<'_, CacheGate>,
    downloads: State<'_, Downloads>,
    turns: State<'_, ExportTurns>,
    request: ExportRequest,
    on_progress: Channel<Option<f64>>,
) -> Result<(), String> {
    let ExportRequest {
        id,
        choice,
        destination,
        gains,
    } = request;
    let cache = folder.cache();
    let export = Export::new(&queue.state(), cache, id, choice, destination, &gains)?;
    let in_use = gate.enter(CacheUse::Export)?;
    queue.set_export_choice(choice);
    let downloads = downloads.inner().clone();
    let turns = turns.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let send = |progress| {
            // Fails only once the window is gone.
            let _ = on_progress.send(progress);
        };
        if choice.format == FormatChoice::M4a {
            fetch_ffmpeg(&export.cache, &downloads, &send)?;
        }
        turns.take(&in_use, |closing| {
            export.run(closing, &mut |progress| send(Some(progress)))
        })
    })
    .await
    .map_err(|e| format!("the export stopped: {e}"))?
}

/// M4A needs ffmpeg. When it has to be fetched, that takes its turn with the other downloads.
fn fetch_ffmpeg(
    cache: &Cache,
    downloads: &Downloads,
    progress: &dyn Fn(Option<f64>),
) -> Result<(), String> {
    let _turn = matches!(find_ffmpeg(cache), Ffmpeg::Download(_))
        .then(|| downloads.turn(|| progress(None)));
    audio::prepare_write(Format::M4a, Some(cache), &mut |_| progress(None))
        .map_err(|e| e.to_string())
}

/// One export of a done song.
#[derive(Debug)]
pub struct Export {
    /// Where the ffmpeg for M4A is.
    cache: Cache,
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
        cache: &Cache,
        id: SongId,
        choice: ExportChoice,
        destination: PathBuf,
        gains: &[f32],
    ) -> Result<Self, String> {
        let done = state.stems_of(id)?;
        if !destination.is_absolute() {
            return Err(format!(
                "{} is not a full folder path",
                destination.display()
            ));
        }
        if gains.len() != done.stems.len() || !gains.iter().all(|gain| (0.0..=1.0).contains(gain)) {
            return Err("the volumes do not fit the song's stems".to_owned());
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
                    file: done.file(name)?,
                    gain,
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            cache: cache.clone(),
            stems,
            base: done.base()?.to_os_string(),
            destination,
            choice,
        })
    }

    /// Starts no file once `closing` is cancelled.
    pub fn run(
        &self,
        closing: &CancellationToken,
        progress: &mut dyn FnMut(f64),
    ) -> Result<(), String> {
        fs::create_dir_all(&self.destination)
            .map_err(|e| format!("cannot use {}: {e}", self.destination.display()))?;
        match self.choice.kind {
            ExportKind::Separate => self.separate(closing, progress),
            ExportKind::Mix => self.mix(closing, progress),
        }
    }

    /// Each stem at its own level (D14).
    fn separate(
        &self,
        closing: &CancellationToken,
        progress: &mut dyn FnMut(f64),
    ) -> Result<(), String> {
        // A read and a write for each stem.
        let steps = (2 * self.stems.len()) as f64;
        for (at, stem) in self.stems.iter().enumerate() {
            let target = self.target(&stem.name);
            // A split FLAC asked to be saved over itself is saved already.
            if !same_file(&target, &stem.file) {
                self.spare_other_split(&target)?;
                let pcm = read(&stem.file)?;
                progress((2 * at + 1) as f64 / steps);
                self.write(&target, &pcm, closing)?;
            }
            progress((2 * at + 2) as f64 / steps);
        }
        Ok(())
    }

    fn mix(
        &self,
        closing: &CancellationToken,
        progress: &mut dyn FnMut(f64),
    ) -> Result<(), String> {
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
        self.write(&self.target("mix"), &mix, closing)?;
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

    fn write(&self, target: &Path, pcm: &Pcm, closing: &CancellationToken) -> Result<(), String> {
        if closing.is_cancelled() {
            return Err("the app is closing".to_owned());
        }
        let format = self.choice.format.into();
        audio::write_with(target, pcm, format, Some(&self.cache), &mut |_| {})
            .map_err(|e| e.to_string())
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
