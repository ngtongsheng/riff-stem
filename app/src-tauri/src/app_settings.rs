//! `app.json`: what the app remembers between starts. The CLI's `settings.json` beside it is never written here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sstem_batch::json_file;

use crate::export::ExportChoice;
use crate::split_settings::SplitSettings;

pub const FILE: &str = "app.json";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    version: u32,
    /// Preset or id of the model of the last run.
    pub last_model: String,
    pub split: SplitSettings,
    /// `None` until the user picks a folder: `Music\Stems`.
    pub save_to: Option<PathBuf>,
    /// The cache folder from the next start on; `None` for the platform's (D3).
    pub cache_folder: Option<PathBuf>,
    pub export: ExportChoice,
}

impl Default for AppSettings {
    fn default() -> Self {
        let split = SplitSettings::default();
        Self {
            version: VERSION,
            last_model: split.model.clone(),
            split,
            save_to: None,
            cache_folder: None,
            export: ExportChoice::default(),
        }
    }
}

/// The settings at `path`, the defaults when there is no file. A file that cannot be used also gives the defaults,
/// with the notice to show.
pub fn load(path: &Path) -> (AppSettings, Option<String>) {
    match read(path) {
        Ok(settings) => (settings, None),
        Err(reason) => (
            AppSettings::default(),
            Some(format!(
                "Saved settings could not be read, so the defaults are used: {reason}"
            )),
        ),
    }
}

fn read(path: &Path) -> Result<AppSettings, String> {
    let settings: AppSettings = json_file::read(path)
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    if settings.version != VERSION {
        return Err(format!(
            "format version {} is not {VERSION}",
            settings.version
        ));
    }
    settings.split.check()?;
    if let Some(folder) = settings.cache_folder.as_ref().filter(|f| !f.is_absolute()) {
        return Err(format!("{} is not a full folder path", folder.display()));
    }
    Ok(settings)
}

/// `Err` holds the notice to show.
pub fn save(path: &Path, settings: &AppSettings) -> Result<(), String> {
    json_file::write(path, settings).map_err(|e| format!("Settings could not be saved: {e}"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use sstem_batch::{DeviceChoice, PrecisionChoice};

    use super::*;

    #[test]
    fn a_missing_file_gives_the_defaults_without_a_notice() {
        let dir = tempfile::tempdir().unwrap();
        let (settings, notice) = load(&dir.path().join(FILE));
        assert_eq!(settings, AppSettings::default());
        assert_eq!(settings.split.model, "best");
        assert!(settings.split.no_normalize);
        assert_eq!(notice, None);
    }

    #[test]
    fn a_file_that_cannot_be_used_gives_the_defaults_and_a_notice() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        for text in [
            "{",
            r#"{"version": 2}"#,
            r#"{"split": {"model": "gone"}}"#,
            r#"{"split": {"model": "best", "window": 256}}"#,
            r#"{"cacheFolder": "sstem"}"#,
        ] {
            fs::write(&path, text).unwrap();
            let (settings, notice) = load(&path);
            assert_eq!(settings, AppSettings::default(), "{text}");
            assert!(notice.is_some(), "{text}");
        }
    }

    #[test]
    fn saved_settings_load_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new").join(FILE);
        let settings = AppSettings {
            last_model: "fast".to_owned(),
            split: SplitSettings {
                model: "fast".to_owned(),
                stems: Some(vec!["vocals".to_owned()]),
                overlap: Some(0.5),
                sample: true,
                device: DeviceChoice::Cpu,
                precision: PrecisionChoice::Fp32,
                ..SplitSettings::default()
            },
            save_to: Some(PathBuf::from("stems")),
            ..AppSettings::default()
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), (settings, None));
    }
}
