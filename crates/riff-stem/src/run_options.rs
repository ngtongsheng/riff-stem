//! One `separate` run's options from its flags and the settings they name (D3, D4, D5).

use std::path::PathBuf;

use riff_stem_runtime::Registry;

use crate::cli::SeparateArgs;
use crate::contract::{ErrorInfo, ErrorKind};
use crate::exit;
use crate::settings::{self, Setting, Settings};

/// What a run does: the savable choices plus what only this run takes.
#[derive(Debug)]
pub struct RunOptions {
    pub inputs: Vec<String>,
    pub setting: Setting,
    pub sample: bool,
    pub force: bool,
    pub max_memory: Option<u64>,
    pub yt_dlp: Option<PathBuf>,
}

/// Applies `--settings` and writes `--save-as`; without either flag the settings file is never touched.
pub fn prepare(args: SeparateArgs) -> Result<RunOptions, ErrorInfo> {
    let (apply, save_as) = (args.settings.clone(), args.save_as.clone());
    if apply.is_none() && save_as.is_none() {
        return Ok(merge(args, None));
    }
    let path = settings::file_path()?;
    let mut settings = settings::load(&path)?;
    let applied = match apply {
        Some(name) => Some(named(&settings, &name)?),
        None => None,
    };
    let options = merge(args, applied);
    if let Some(name) = save_as {
        settings.presets.insert(name, savable(&options.setting)?);
        settings::save(&path, &settings)?;
    }
    Ok(options)
}

fn named(settings: &Settings, name: &str) -> Result<Setting, ErrorInfo> {
    settings.presets.get(name).cloned().ok_or_else(|| {
        let names: Vec<&str> = settings.presets.keys().map(String::as_str).collect();
        let saved = if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        };
        ErrorInfo::new(
            ErrorKind::Input,
            format!("no settings named `{name}`; saved: {saved}"),
        )
    })
}

/// An explicit flag wins over the saved value, which wins over the default (D4).
fn merge(args: SeparateArgs, saved: Option<Setting>) -> RunOptions {
    let model = args.model.or(args.preset);
    let mut base = saved.unwrap_or_default();
    // These belong to the saved model, so another model starts without them.
    if model.is_some() {
        base.stems = None;
        base.overlap = None;
        base.denoise = false;
    }
    RunOptions {
        inputs: args.inputs,
        setting: Setting {
            out: args.out.or(base.out),
            format: args.format.unwrap_or(base.format),
            model: model.unwrap_or(base.model),
            stems: args.stems.or(base.stems),
            overlap: args.overlap.or(base.overlap),
            denoise: args.denoise || base.denoise,
            device: args.device.unwrap_or(base.device),
            precision: args.precision.unwrap_or(base.precision),
        },
        sample: args.sample,
        force: args.force,
        max_memory: args.max_memory,
        yt_dlp: args.yt_dlp,
    }
}

/// `setting` as it is stored: a model and stems that exist, and an output folder that means the same from any
/// directory (D3, D5).
fn savable(setting: &Setting) -> Result<Setting, ErrorInfo> {
    let registry = Registry::embedded().map_err(|e| exit::runtime_error(&e))?;
    let model = registry
        .find(&setting.model)
        .map_err(|e| exit::runtime_error(&e))?;
    let mut wanted = setting.stems.iter().flatten();
    if let Some(unknown) = wanted.find(|stem| !model.stems.contains(stem)) {
        return Err(ErrorInfo::new(
            ErrorKind::Input,
            format!(
                "unknown stem `{unknown}`; `{}` has {}",
                model.id,
                model.stems.join(", ")
            ),
        ));
    }
    let out = setting
        .out
        .as_ref()
        .map(std::path::absolute)
        .transpose()
        .map_err(|e| {
            ErrorInfo::new(
                ErrorKind::Input,
                format!("cannot use the output folder: {e}"),
            )
        })?;
    Ok(Setting {
        out,
        ..setting.clone()
    })
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::cli::{Cli, Command, DeviceArg, FormatArg, PrecisionArg};

    fn args(flags: &[&str]) -> SeparateArgs {
        let argv = [&["riff-stem", "separate", "song.wav"][..], flags].concat();
        match Cli::try_parse_from(argv).unwrap().command {
            Command::Separate(args) => *args,
            other => panic!("parsed {other:?}"),
        }
    }

    fn saved() -> Setting {
        Setting {
            out: Some(PathBuf::from("saved-out")),
            format: FormatArg::Flac,
            model: "fast".to_owned(),
            stems: Some(vec!["vocals".to_owned()]),
            overlap: Some(0.5),
            denoise: true,
            device: DeviceArg::Cpu,
            precision: PrecisionArg::Fp32,
        }
    }

    #[test]
    fn without_flags_or_settings_the_defaults_apply() {
        assert_eq!(merge(args(&[]), None).setting, Setting::default());
    }

    #[test]
    fn saved_values_replace_the_defaults() {
        assert_eq!(merge(args(&[]), Some(saved())).setting, saved());
    }

    #[test]
    fn explicit_flags_win_over_saved_values() {
        let flags = [
            "--out",
            "o",
            "--format",
            "mp3",
            "--stems",
            "instrumental",
            "--overlap",
            "0.1",
            "--device",
            "auto",
            "--precision",
            "fp16",
        ];
        let expected = Setting {
            out: Some(PathBuf::from("o")),
            format: FormatArg::Mp3,
            stems: Some(vec!["instrumental".to_owned()]),
            overlap: Some(0.1),
            device: DeviceArg::Auto,
            precision: PrecisionArg::Fp16,
            ..saved()
        };
        assert_eq!(merge(args(&flags), Some(saved())).setting, expected);
    }

    #[test]
    fn an_explicit_model_drops_the_saved_model_options() {
        for flag in ["--model", "--preset"] {
            let merged = merge(args(&[flag, "best"]), Some(saved())).setting;
            let expected = Setting {
                model: "best".to_owned(),
                stems: None,
                overlap: None,
                denoise: false,
                ..saved()
            };
            assert_eq!(merged, expected, "{flag}");
        }
    }
}
