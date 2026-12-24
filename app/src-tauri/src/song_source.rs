//! What the user adds to the queue: audio files, folders of them, and links.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::Url;

const AUDIO: [&str; 6] = ["mp3", "m4a", "flac", "wav", "ogg", "opus"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    Link(String),
}

impl Source {
    /// What the row shows until a link's title is known.
    pub fn name(&self) -> String {
        match self {
            Self::File(path) => path
                .file_stem()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            Self::Link(link) => link.clone(),
        }
    }

    /// Equal for two spellings of one song.
    pub fn key(&self) -> PathBuf {
        match self {
            Self::File(path) => fs::canonicalize(path).unwrap_or_else(|_| path.clone()),
            Self::Link(link) => PathBuf::from(link),
        }
    }
}

/// The songs behind `paths` and `links`, in order, and one line for each thing that is not a song.
pub fn collect(paths: &[PathBuf], links: &[String]) -> (Vec<Source>, Vec<String>) {
    let mut songs = Vec::new();
    let mut problems = Vec::new();
    for path in paths {
        if path.is_dir() {
            add_folder(path, &mut songs, &mut problems);
        } else if !path.is_file() {
            problems.push(format!("{} does not exist", path.display()));
        } else if is_audio(path) {
            songs.push(Source::File(path.clone()));
        } else {
            problems.push(format!(
                "{} is not one of {}",
                path.display(),
                AUDIO.join(", ")
            ));
        }
    }
    for link in links {
        match Url::parse(link.trim()) {
            Ok(url) if matches!(url.scheme(), "http" | "https") => {
                songs.push(Source::Link(url.into()));
            }
            _ => problems.push(format!("{link} is not an http or https link")),
        }
    }
    (songs, problems)
}

/// Adds the folder's audio files by name, then those of its subfolders. Links to other folders are not followed.
fn add_folder(folder: &Path, songs: &mut Vec<Source>, problems: &mut Vec<String>) {
    let mut files = Vec::new();
    let mut folders = Vec::new();
    let read = fs::read_dir(folder).and_then(|entries| {
        for entry in entries {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() && is_audio(&entry.path()) {
                files.push(entry.path());
            }
        }
        Ok(())
    });
    if let Err(e) = read {
        problems.push(format!("cannot read {}: {e}", folder.display()));
    }
    files.sort();
    folders.sort();
    songs.extend(files.into_iter().map(Source::File));
    for folder in folders {
        add_folder(&folder, songs, problems);
    }
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| AUDIO.iter().any(|a| a.eq_ignore_ascii_case(extension)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_adds_its_audio_files_with_subfolders() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join("album");
        fs::create_dir(&inner).unwrap();
        for file in ["b.mp3", "a.FLAC", "cover.jpg", "album/c.opus"] {
            fs::write(dir.path().join(file), b"").unwrap();
        }
        let (songs, problems) = collect(&[dir.path().to_owned()], &[]);
        let names: Vec<_> = songs.iter().map(Source::name).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert!(problems.is_empty());
    }

    #[test]
    fn only_http_and_https_links_are_songs() {
        let links = [
            " https://example.com/a?v=1 ",
            "HTTP://example.com/b",
            "ftp://example.com/c",
            "file:///C:/song.mp3",
            "--exec",
            "example.com",
        ]
        .map(str::to_owned);
        let (songs, problems) = collect(&[], &links);
        assert_eq!(
            songs,
            ["https://example.com/a?v=1", "http://example.com/b"].map(|l| Source::Link(l.into()))
        );
        assert_eq!(problems.len(), 4);
    }

    #[test]
    fn other_files_are_reported_beside_the_songs() {
        let dir = tempfile::tempdir().unwrap();
        let [song, text, missing] = ["a.wav", "a.txt", "b.wav"].map(|f| dir.path().join(f));
        fs::write(&song, b"").unwrap();
        fs::write(&text, b"").unwrap();
        let (songs, problems) = collect(&[song.clone(), text, missing], &[]);
        assert_eq!(songs, [Source::File(song)]);
        assert_eq!(problems.len(), 2);
    }
}
