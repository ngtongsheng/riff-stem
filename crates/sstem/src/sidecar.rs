//! The `<base>.sstem.json` file beside the stems that lets a rerun skip separation (P14, D9).

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sstem_core::Options;
use sstem_core::audio::Format;

use crate::contract::StemFile;

const AUTO: &str = "auto";

pub fn hash_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut block = vec![0; 1 << 20];
    loop {
        match file.read(&mut block) {
            Ok(0) => return Ok(format!("{:x}", hasher.finalize())),
            Ok(n) => hasher.update(&block[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

/// Everything that decides what the stems contain. The device is deliberately not part of it (D9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    input_sha256: String,
    model: String,
    /// The requested precision: `auto` or the value.
    precision: String,
    /// Sorted; `None` keeps every stem.
    stems: Option<Vec<String>>,
    /// `None`: the model's own. Absent, like `denoise`, in sidecars written before the option existed.
    #[serde(default)]
    overlap: Option<f64>,
    #[serde(default)]
    denoise: bool,
    /// Absent, like the three below, in sidecars written before the VR options existed.
    #[serde(default)]
    window: Option<u32>,
    #[serde(default)]
    aggression: Option<i32>,
    #[serde(default)]
    tta: bool,
    #[serde(default)]
    post_process: bool,
    /// Absent in sidecars written before `--no-normalize` existed.
    #[serde(default)]
    no_normalize: bool,
    /// Absent in sidecars written before `--sample` existed.
    #[serde(default)]
    sample: bool,
    format: String,
    version: String,
}

impl Key {
    pub fn new(input_sha256: String, model: String, options: &Options, sample: bool) -> Self {
        let stems = options.stems.clone().map(|mut stems| {
            stems.sort();
            stems.dedup();
            stems
        });
        Self {
            input_sha256,
            model,
            precision: options.precision.map_or(AUTO, |p| p.as_str()).to_owned(),
            stems,
            overlap: options.overlap,
            denoise: options.denoise,
            window: options.window,
            aggression: options.aggression,
            tta: options.tta,
            post_process: options.post_process,
            no_normalize: options.no_normalize,
            sample,
            format: match options.format {
                Format::Wav => "wav",
                Format::Flac => "flac",
                Format::Mp3 => "mp3",
                Format::M4a => "m4a",
            }
            .to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }

    /// Whether outputs recorded under `self` answer `requested`; a requested `auto` takes any precision.
    fn matches(&self, requested: &Self) -> bool {
        let precision = if requested.precision == AUTO {
            self.precision.clone()
        } else {
            requested.precision.clone()
        };
        *self
            == Self {
                precision,
                ..requested.clone()
            }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Sidecar {
    key: Key,
    stems: Vec<Recorded>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Recorded {
    name: String,
    /// File name inside the output directory.
    file: String,
}

pub fn path(out_dir: &Path, base: &str) -> PathBuf {
    out_dir.join(format!("{base}.sstem.json"))
}

/// The stems recorded at `path`, if its key matches and every one of them is still on disk. A sidecar that is
/// missing or cannot be understood is a miss: the run that follows replaces it.
pub fn read(path: &Path, requested: &Key) -> Option<Vec<StemFile>> {
    let sidecar: Sidecar = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    if sidecar.stems.is_empty() || !sidecar.key.matches(requested) {
        return None;
    }
    let out_dir = path.parent()?;
    sidecar
        .stems
        .into_iter()
        .map(|stem| {
            let file = out_dir.join(&stem.file);
            let plain = Path::new(&stem.file).file_name() == Some(OsStr::new(&stem.file));
            (plain && file.is_file()).then(|| StemFile {
                name: stem.name,
                path: file.display().to_string(),
            })
        })
        .collect()
}

/// Deletes the sidecar, before its stems are overwritten: a run that stops halfway must not leave a hit behind.
pub fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        // NotADirectory: the output directory is a file, which the stem write reports.
        Err(e)
            if !matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Err(e)
        }
        _ => Ok(()),
    }
}

/// Records `stems`, already written beside `path`, through `.part` and a rename.
pub fn write(path: &Path, key: Key, stems: &[StemFile]) -> io::Result<()> {
    let stems = stems
        .iter()
        .filter_map(|stem| {
            Some(Recorded {
                name: stem.name.clone(),
                file: Path::new(&stem.path).file_name()?.to_str()?.to_owned(),
            })
        })
        .collect();
    let json = serde_json::to_vec_pretty(&Sidecar { key, stems }).map_err(io::Error::other)?;
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = fs::write(&part, json).and_then(|()| fs::rename(&part, path));
    if result.is_err() {
        // Best effort: the write error is the one worth reporting.
        let _ = fs::remove_file(&part);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use sstem_core::Precision;

    fn key(precision: Option<Precision>) -> Key {
        let options = Options {
            precision,
            ..Options::default()
        };
        Key::new("hash".to_owned(), "model".to_owned(), &options, false)
    }

    #[test]
    fn requested_auto_matches_any_recorded_precision() {
        for recorded in [None, Some(Precision::Fp16), Some(Precision::Fp32)] {
            assert!(key(recorded).matches(&key(None)));
        }
    }

    #[test]
    fn a_requested_precision_matches_only_itself() {
        let requested = key(Some(Precision::Fp16));
        assert!(key(Some(Precision::Fp16)).matches(&requested));
        assert!(!key(Some(Precision::Fp32)).matches(&requested));
        assert!(!key(None).matches(&requested));
    }

    #[test]
    fn overlap_and_denoise_are_part_of_the_key() {
        let with = |overlap, denoise| {
            let options = Options {
                overlap,
                denoise,
                ..Options::default()
            };
            Key::new("hash".to_owned(), "model".to_owned(), &options, false)
        };
        let plain = with(None, false);
        for other in [with(Some(0.5), false), with(None, true)] {
            assert!(!plain.matches(&other));
            assert!(!other.matches(&plain));
        }
        assert!(!with(Some(0.5), false).matches(&with(Some(0.75), false)));
    }

    #[test]
    fn sample_is_part_of_the_key() {
        let sampled = Key::new(
            "hash".to_owned(),
            "model".to_owned(),
            &Options::default(),
            true,
        );
        assert!(!sampled.matches(&key(None)));
        assert!(!key(None).matches(&sampled));
    }

    #[test]
    fn a_key_without_the_newer_options_still_parses_as_the_defaults() {
        let mut json = serde_json::to_value(key(None)).unwrap();
        let fields = json.as_object_mut().unwrap();
        fields.remove("overlap");
        fields.remove("denoise");
        fields.remove("window");
        fields.remove("aggression");
        fields.remove("tta");
        fields.remove("post_process");
        fields.remove("no_normalize");
        fields.remove("sample");
        let old: Key = serde_json::from_value(json).unwrap();
        assert!(old.matches(&key(None)));
    }

    #[test]
    fn a_file_hashes_like_its_bytes_across_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("input");
        let bytes = vec![7; (1 << 20) + 3];
        fs::write(&file, &bytes).unwrap();
        assert_eq!(hash_file(&file).unwrap(), hash_bytes(&bytes));
    }
}
