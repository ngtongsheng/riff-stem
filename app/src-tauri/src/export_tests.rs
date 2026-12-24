use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use sstem_batch::FormatChoice;
use sstem_core::CancellationToken;
use sstem_core::audio::{self, Format, Pcm};
use sstem_runtime::Cache;

use crate::cache_use::{CacheGate, CacheUse};
use crate::export::{Export, ExportChoice, ExportKind};
use crate::export_turns::ExportTurns;
use crate::state::{AppState, SongState, Stems};

/// Never read: no test saves an M4A.
fn cache() -> Cache {
    Cache::new("unused")
}

const FRAMES: usize = 5_000;

/// Stereo audio that differs between the two seeds and the two channels.
fn signal(seed: f32) -> Pcm {
    let wave = |step: f32| {
        (0..FRAMES)
            .map(|frame| (frame as f32 * step * seed).sin() * 0.4)
            .collect()
    };
    Pcm {
        channels: [wave(0.01), wave(0.03)],
    }
}

/// A done song "Song" with a vocals and an instrumental FLAC in `<dir>/Song`.
fn split_song(dir: &Path) -> (AppState, PathBuf) {
    let folder = dir.join("Song");
    fs::create_dir(&folder).unwrap();
    for (stem, seed) in [("vocals", 1.0), ("instrumental", 2.0)] {
        let file = folder.join(format!("Song.{stem}.flac"));
        audio::write(&file, &signal(seed), Format::Flac).unwrap();
    }
    fs::write(folder.join("Song.sstem.json"), "{}").unwrap();
    let state = AppState::of_songs([SongState::Done(Stems {
        model: "model".to_owned(),
        folder: folder.display().to_string(),
        stems: vec!["vocals".to_owned(), "instrumental".to_owned()],
    })]);
    (state, folder)
}

fn export(
    state: &AppState,
    kind: ExportKind,
    format: FormatChoice,
    destination: &Path,
    gains: [f32; 2],
) -> Result<(), String> {
    let choice = ExportChoice { kind, format };
    Export::new(state, &cache(), 1, choice, destination.to_owned(), &gains)?
        .run(&CancellationToken::new(), &mut |_| {})
}

fn assert_close(file: &Path, expected: &Pcm) {
    let actual = audio::load_path(file).unwrap();
    for (actual, expected) in actual.channels.iter().zip(&expected.channels) {
        assert_eq!(actual.len(), expected.len());
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-3, "{}: {a} is not {e}", file.display());
        }
    }
}

/// The names in `folder`, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_mix_is_the_sum_of_the_stems_times_their_gains() {
    let dir = tempfile::tempdir().unwrap();
    let (state, _) = split_song(dir.path());
    let out = dir.path().join("out");

    let gains = [0.5, 1.0];
    export(&state, ExportKind::Mix, FormatChoice::Flac, &out, gains).unwrap();

    let (vocals, mut expected) = (signal(1.0), signal(2.0));
    for (sum, channel) in expected.channels.iter_mut().zip(&vocals.channels) {
        for (total, sample) in sum.iter_mut().zip(channel) {
            *total += sample * 0.5;
        }
    }
    assert_close(&out.join("Song.mix.flac"), &expected);
    assert_eq!(names(&out), ["Song.mix.flac"]);
}

#[test]
fn separate_stems_keep_their_level_and_replace_an_older_export() {
    let dir = tempfile::tempdir().unwrap();
    let (state, _) = split_song(dir.path());
    let out = dir.path().join("out");
    fs::create_dir(&out).unwrap();
    fs::write(out.join("Song.vocals.wav"), "old").unwrap();

    // The gains are for a mix only.
    let gains = [0.0, 0.25];
    export(&state, ExportKind::Separate, FormatChoice::Wav, &out, gains).unwrap();

    assert_close(&out.join("Song.vocals.wav"), &signal(1.0));
    assert_close(&out.join("Song.instrumental.wav"), &signal(2.0));
    assert_eq!(names(&out), ["Song.instrumental.wav", "Song.vocals.wav"]);
}

#[test]
fn flac_into_the_songs_folder_leaves_the_split_files_as_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let (state, folder) = split_song(dir.path());
    let before = names(&folder);
    let bytes = || {
        before
            .iter()
            .map(|name| fs::read(folder.join(name)).unwrap())
    };
    let original: Vec<_> = bytes().collect();

    let mut last = 0.0;
    let choice = ExportChoice {
        kind: ExportKind::Separate,
        format: FormatChoice::Flac,
    };
    Export::new(&state, &cache(), 1, choice, folder.clone(), &[1.0, 1.0])
        .unwrap()
        .run(&CancellationToken::new(), &mut |progress| last = progress)
        .unwrap();

    assert_eq!(names(&folder), before);
    assert!(bytes().eq(original));
    assert_eq!(last, 1.0);
}

#[test]
fn the_split_flacs_of_another_folder_are_not_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let (state, _) = split_song(dir.path());
    let other = tempfile::tempdir().unwrap();
    let (_, folder) = split_song(other.path());
    fs::write(folder.join("Song.vocals.flac"), "other").unwrap();

    let gains = [1.0, 1.0];
    let result = export(
        &state,
        ExportKind::Separate,
        FormatChoice::Flac,
        &folder,
        gains,
    );

    assert!(result.is_err());
    assert_eq!(fs::read(folder.join("Song.vocals.flac")).unwrap(), b"other");
}

#[test]
fn an_unwritable_destination_is_an_error_and_leaves_no_part_file() {
    let dir = tempfile::tempdir().unwrap();
    let (state, _) = split_song(dir.path());
    let gains = [1.0, 1.0];

    let file = dir.path().join("file");
    fs::write(&file, "not a folder").unwrap();
    let result = export(&state, ExportKind::Mix, FormatChoice::Wav, &file, gains);
    assert!(result.is_err());

    // The `.part` file can be written here, but not renamed onto a folder.
    let out = dir.path().join("out");
    fs::create_dir_all(out.join("Song.mix.wav")).unwrap();
    let result = export(&state, ExportKind::Mix, FormatChoice::Wav, &out, gains);
    assert!(result.is_err());
    assert_eq!(names(&out), ["Song.mix.wav"]);
}

#[test]
fn closing_the_app_waits_for_the_file_being_written_and_starts_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let (state, _) = split_song(dir.path());
    let out = dir.path().join("out");
    let choice = ExportChoice {
        kind: ExportKind::Separate,
        format: FormatChoice::Wav,
    };
    let export = Export::new(&state, &cache(), 1, choice, out.clone(), &[1.0, 1.0]).unwrap();
    let gate = CacheGate::default();
    let in_use = gate.enter(CacheUse::Export).unwrap();
    let turns = ExportTurns::default();
    let ended = AtomicBool::new(false);
    let (started, start) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            let result = turns.take(&in_use, |closing| {
                let result = export.run(closing, &mut |_| {
                    // Stands between the read and the write of a file until the app closes.
                    started.send(()).unwrap();
                    while !closing.is_cancelled() {
                        thread::yield_now();
                    }
                });
                ended.store(true, Ordering::SeqCst);
                result
            });
            assert!(result.is_err());
        });
        start.recv_timeout(Duration::from_secs(20)).unwrap();
        assert!(gate.clear(|| ()).is_err());
        turns.close(Duration::from_secs(20));
        assert!(ended.load(Ordering::SeqCst));
    });
    assert_eq!(names(&out), [""; 0]);
}

#[test]
fn what_cannot_be_saved_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (state, _) = split_song(dir.path());
    let choice = ExportChoice {
        kind: ExportKind::Mix,
        format: FormatChoice::Wav,
    };
    let new = |id, destination: &Path, gains: &[f32]| {
        Export::new(&state, &cache(), id, choice, destination.to_owned(), gains)
    };

    assert!(new(1, dir.path(), &[0.0, 0.0]).is_err());
    assert!(new(1, dir.path(), &[1.0]).is_err());
    assert!(new(1, dir.path(), &[1.0, 2.0]).is_err());
    assert!(new(1, dir.path(), &[f32::NAN, 1.0]).is_err());
    assert!(new(1, Path::new("relative"), &[1.0, 1.0]).is_err());
    assert!(new(2, dir.path(), &[1.0, 1.0]).is_err());
}
