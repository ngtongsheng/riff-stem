//! `settings.json`: its format, where it lives, and how it is read and replaced (D2).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::cli::{DeviceArg, FormatArg, PrecisionArg};
use crate::contract::{ErrorInfo, ErrorKind};

const FILE: &str = "settings.json";
const VERSION: u32 = 1;
const MAX_NAME_CHARS: usize = 64;

/// What one saved setting holds (D3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    /// `None`: the current directory of the run that applies it.
    pub out: Option<PathBuf>,
    pub format: FormatArg,
    /// A preset or a model id.
    pub model: String,
    pub stems: Option<Vec<String>>,
    pub overlap: Option<f64>,
    pub denoise: bool,
    /// Absent, like the other VR settings, in files written before they existed.
    #[serde(default)]
    pub window: Option<u32>,
    #[serde(default)]
    pub aggression: Option<i32>,
    #[serde(default)]
    pub tta: bool,
    #[serde(default)]
    pub post_process: bool,
    pub device: DeviceArg,
    pub precision: PrecisionArg,
}

/// The built-in defaults of `separate`.
impl Default for Setting {
    fn default() -> Self {
        Self {
            out: None,
            format: FormatArg::Wav,
            model: "best".to_owned(),
            stems: None,
            overlap: None,
            denoise: false,
            window: None,
            aggression: None,
            tta: false,
            post_process: false,
            device: DeviceArg::Auto,
            precision: PrecisionArg::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    version: u32,
    #[serde(default)]
    pub presets: BTreeMap<String, Setting>,
    #[serde(default)]
    pub last_input_dir: Option<PathBuf>,
    #[serde(default)]
    pub last_output_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            presets: BTreeMap::new(),
            last_input_dir: None,
            last_output_dir: None,
        }
    }
}

/// The rule for the name of a saved setting.
pub fn parse_name(name: &str) -> Result<String, String> {
    if name.trim().is_empty()
        || name.chars().count() > MAX_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(format!(
            "a name is 1 to {MAX_NAME_CHARS} characters, not blank, without control characters"
        ));
    }
    Ok(name.to_owned())
}

/// The path of the user's `settings.json`.
pub fn file_path() -> Result<PathBuf, ErrorInfo> {
    resolve_dir(|name| std::env::var_os(name))
        .map(|dir| dir.join(FILE))
        .ok_or_else(|| {
            ErrorInfo::new(
                ErrorKind::Input,
                "no config directory; set RIFF_STEM_CONFIG",
            )
        })
}

fn resolve_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = get("RIFF_STEM_CONFIG") {
        return Some(dir);
    }
    if cfg!(windows) {
        get("APPDATA").map(|p| p.join("riff-stem"))
    } else if cfg!(target_os = "macos") {
        get("HOME").map(|p| p.join("Library/Application Support/riff-stem"))
    } else {
        get("XDG_CONFIG_HOME")
            .or_else(|| get("HOME").map(|p| p.join(".config")))
            .map(|p| p.join("riff-stem"))
    }
}

/// The settings at `path`; a missing file is empty settings.
pub fn load(path: &Path) -> Result<Settings, ErrorInfo> {
    let unreadable = |reason: String| {
        ErrorInfo::new(
            ErrorKind::Input,
            format!("cannot read settings file {}: {reason}", path.display()),
        )
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        // NotADirectory: the config directory is a file, which a save reports.
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(Settings::default());
        }
        Err(e) => return Err(unreadable(e.to_string())),
    };
    let settings: Settings =
        serde_json::from_slice(&bytes).map_err(|e| unreadable(e.to_string()))?;
    if settings.version != VERSION {
        return Err(unreadable(format!(
            "format version {} is not {VERSION}",
            settings.version
        )));
    }
    Ok(settings)
}

/// Replaces the file at `path` through a temp file beside it, so a stopped run leaves the old one whole.
pub fn save(path: &Path, settings: &Settings) -> Result<(), ErrorInfo> {
    write_replacing(path, settings).map_err(|e| {
        ErrorInfo::new(
            ErrorKind::Output,
            format!("cannot write settings file {}: {e}", path.display()),
        )
    })
}

fn write_replacing(path: &Path, settings: &Settings) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = path.with_extension(format!("{}.part", std::process::id()));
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

    fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| OsString::from(v))
        }
    }

    #[test]
    fn override_wins_over_platform_default() {
        let env = env_of(&[
            ("RIFF_STEM_CONFIG", "/x"),
            ("HOME", "/h"),
            ("APPDATA", "/a"),
        ]);
        assert_eq!(resolve_dir(env), Some(PathBuf::from("/x")));
    }

    #[test]
    fn nothing_set_means_no_directory() {
        assert_eq!(resolve_dir(env_of(&[("RIFF_STEM_CONFIG", "")])), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_uses_roaming_app_data() {
        let env = env_of(&[("APPDATA", "C:\\R")]);
        assert_eq!(
            resolve_dir(env),
            Some(PathBuf::from("C:\\R").join("riff-stem"))
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_uses_application_support() {
        assert_eq!(
            resolve_dir(env_of(&[("HOME", "/h")])),
            Some(PathBuf::from("/h/Library/Application Support/riff-stem"))
        );
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn linux_prefers_xdg_then_home() {
        let both = env_of(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/h")]);
        assert_eq!(resolve_dir(both), Some(PathBuf::from("/xdg/riff-stem")));
        assert_eq!(
            resolve_dir(env_of(&[("HOME", "/h")])),
            Some(PathBuf::from("/h/.config/riff-stem"))
        );
    }

    #[test]
    fn a_name_is_bounded_and_printable() {
        let longest = "é".repeat(64);
        assert_eq!(parse_name(&longest), Ok(longest.clone()));
        for bad in ["", "  ", "a\nb", &format!("{longest}é")] {
            assert!(parse_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn saved_settings_load_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new").join(FILE);
        assert_eq!(load(&path).unwrap(), Settings::default());

        let mut settings = Settings {
            last_input_dir: Some(PathBuf::from("in")),
            ..Settings::default()
        };
        let setting = Setting {
            out: Some(PathBuf::from("stems")),
            format: FormatArg::Flac,
            stems: Some(vec!["vocals".to_owned()]),
            overlap: Some(0.5),
            denoise: true,
            device: DeviceArg::Cpu,
            precision: PrecisionArg::Fp32,
            ..Setting::default()
        };
        settings.presets.insert("karaoke".to_owned(), setting);
        save(&path, &settings).unwrap();
        // The second save replaces the file.
        save(&path, &settings).unwrap();
        assert_eq!(load(&path).unwrap(), settings);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_setting_saved_before_the_vr_options_loads_with_their_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let old = r#"{"version": 1, "presets": {"kara": {"out": null, "format": "wav", "model": "best",
            "stems": null, "overlap": null, "denoise": false, "device": "auto", "precision": "auto"}}}"#;
        fs::write(&path, old).unwrap();
        assert_eq!(load(&path).unwrap().presets["kara"], Setting::default());
    }

    #[test]
    fn a_malformed_or_newer_file_is_an_error_naming_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        for text in ["{", r#"{"version": 2}"#] {
            fs::write(&path, text).unwrap();
            let error = load(&path).unwrap_err();
            assert_eq!(error.kind, ErrorKind::Input);
            assert!(error.message.contains(FILE), "{}", error.message);
        }
    }
}
