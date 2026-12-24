//! `settings.json`: its format, where it lives, and how it is read and replaced (D2).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sstem_core::Options;

use crate::{DeviceChoice, Error, ErrorKind, FormatChoice, PrecisionChoice, Result, json_file};

const FILE: &str = "settings.json";
const VERSION: u32 = 1;
const MAX_NAME_CHARS: usize = 64;

/// What one saved setting holds (D3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    /// `None`: the current directory of the run that applies it.
    pub out: Option<PathBuf>,
    pub format: FormatChoice,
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
    /// Absent in files written before it existed.
    #[serde(default)]
    pub no_normalize: bool,
    pub device: DeviceChoice,
    pub precision: PrecisionChoice,
}

/// The built-in defaults of `separate`.
impl Default for Setting {
    fn default() -> Self {
        Self {
            out: None,
            format: FormatChoice::Wav,
            model: "best".to_owned(),
            stems: None,
            overlap: None,
            denoise: false,
            window: None,
            aggression: None,
            tta: false,
            post_process: false,
            no_normalize: false,
            device: DeviceChoice::Auto,
            precision: PrecisionChoice::Auto,
        }
    }
}

impl Setting {
    /// What to separate with; the output folder is not part of it.
    pub fn options(&self) -> Options {
        Options {
            model: self.model.clone(),
            device: self.device.into(),
            precision: self.precision.precision(),
            stems: self.stems.clone(),
            overlap: self.overlap,
            denoise: self.denoise,
            window: self.window,
            aggression: self.aggression,
            tta: self.tta,
            post_process: self.post_process,
            no_normalize: self.no_normalize,
            format: self.format.into(),
            ..Options::default()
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
pub fn file_path() -> Result<PathBuf> {
    config_dir().map(|dir| dir.join(FILE))
}

/// The folder `settings.json` lives in; it may not exist yet.
pub fn config_dir() -> Result<PathBuf> {
    resolve_dir(|name| std::env::var_os(name))
        .ok_or_else(|| Error::new(ErrorKind::Input, "no config directory; set SSTEM_CONFIG"))
}

fn resolve_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = get("SSTEM_CONFIG") {
        return Some(dir);
    }
    if cfg!(windows) {
        get("APPDATA").map(|p| p.join("sstem"))
    } else if cfg!(target_os = "macos") {
        get("HOME").map(|p| p.join("Library/Application Support/sstem"))
    } else {
        get("XDG_CONFIG_HOME")
            .or_else(|| get("HOME").map(|p| p.join(".config")))
            .map(|p| p.join("sstem"))
    }
}

/// The settings at `path`; a missing file is empty settings.
pub fn load(path: &Path) -> Result<Settings> {
    let unreadable = |reason: String| {
        Error::new(
            ErrorKind::Input,
            format!("cannot read settings file {}: {reason}", path.display()),
        )
    };
    let settings: Settings = json_file::read(path)
        .map_err(|e| unreadable(e.to_string()))?
        .unwrap_or_default();
    if settings.version != VERSION {
        return Err(unreadable(format!(
            "format version {} is not {VERSION}",
            settings.version
        )));
    }
    Ok(settings)
}

pub fn save(path: &Path, settings: &Settings) -> Result<()> {
    json_file::write(path, settings).map_err(|e| {
        Error::new(
            ErrorKind::Output,
            format!("cannot write settings file {}: {e}", path.display()),
        )
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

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
        let env = env_of(&[("SSTEM_CONFIG", "/x"), ("HOME", "/h"), ("APPDATA", "/a")]);
        assert_eq!(resolve_dir(env), Some(PathBuf::from("/x")));
    }

    #[test]
    fn nothing_set_means_no_directory() {
        assert_eq!(resolve_dir(env_of(&[("SSTEM_CONFIG", "")])), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_uses_roaming_app_data() {
        let env = env_of(&[("APPDATA", "C:\\R")]);
        assert_eq!(resolve_dir(env), Some(PathBuf::from("C:\\R").join("sstem")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_uses_application_support() {
        assert_eq!(
            resolve_dir(env_of(&[("HOME", "/h")])),
            Some(PathBuf::from("/h/Library/Application Support/sstem"))
        );
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn linux_prefers_xdg_then_home() {
        let both = env_of(&[("XDG_CONFIG_HOME", "/xdg"), ("HOME", "/h")]);
        assert_eq!(resolve_dir(both), Some(PathBuf::from("/xdg/sstem")));
        assert_eq!(
            resolve_dir(env_of(&[("HOME", "/h")])),
            Some(PathBuf::from("/h/.config/sstem"))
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
            format: FormatChoice::Flac,
            stems: Some(vec!["vocals".to_owned()]),
            overlap: Some(0.5),
            denoise: true,
            device: DeviceChoice::Cpu,
            precision: PrecisionChoice::Fp32,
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
    fn a_setting_saved_before_the_newer_options_loads_with_their_defaults() {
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
