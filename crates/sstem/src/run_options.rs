//! One `separate` run's options from its flags and the settings they name (D3, D4, D5).

use std::path::PathBuf;

use sstem_core::Options;
use sstem_runtime::Registry;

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
        base.window = None;
        base.aggression = None;
        base.tta = false;
        base.post_process = false;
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
            window: args.window.or(base.window),
            aggression: args.aggression.or(base.aggression),
            tta: args.tta || base.tta,
            post_process: args.post_process || base.post_process,
            no_normalize: args.no_normalize || base.no_normalize,
            device: args.device.unwrap_or(base.device),
            precision: args.precision.unwrap_or(base.precision),
        },
        sample: args.sample,
        force: args.force,
        max_memory: args.max_memory,
        yt_dlp: args.yt_dlp,
    }
}

/// `setting` as it is stored: a model that exists and can run with it, and an output folder that means the same from any
/// directory (D3, D5).
fn savable(setting: &Setting) -> Result<Setting, ErrorInfo> {
    let registry = Registry::embedded().map_err(|e| exit::runtime_error(&e))?;
    let model = registry
        .find(&setting.model)
        .map_err(|e| exit::runtime_error(&e))?;
    let options = Options {
        stems: setting.stems.clone(),
        overlap: setting.overlap,
        denoise: setting.denoise,
        window: setting.window,
        aggression: setting.aggression,
        tta: setting.tta,
        post_process: setting.post_process,
        ..Options::default()
    };
    options.check(model).map_err(|e| exit::core_error(&e))?;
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
        let argv = [&["sstem", "separate", "song.wav"][..], flags].concat();
        match Cli::try_parse_from(argv).unwrap().command {
            Some(Command::Separate(args)) => *args,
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
            window: Some(512),
            aggression: Some(-5),
            tta: true,
            post_process: true,
            no_normalize: true,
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
            "--window",
            "1024",
            "--aggression",
            "-100",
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
            window: Some(1024),
            aggression: Some(-100),
            device: DeviceArg::Auto,
            precision: PrecisionArg::Fp16,
            ..saved()
        };
        assert_eq!(merge(args(&flags), Some(saved())).setting, expected);
    }

    #[test]
    fn switches_are_off_by_default_and_turn_on_by_flag() {
        let flags = [
            "--tta",
            "--post-process",
            "--no-normalize",
            "--aggression=-5",
        ];
        let expected = Setting {
            aggression: Some(-5),
            tta: true,
            post_process: true,
            no_normalize: true,
            ..Setting::default()
        };
        assert_eq!(merge(args(&flags), None).setting, expected);
    }

    #[test]
    fn a_window_or_aggression_out_of_range_does_not_parse() {
        for flags in [
            ["--window", "256"],
            ["--window", "-320"],
            ["--aggression", "101"],
            ["--aggression", "-101"],
            ["--aggression", "0.5"],
        ] {
            let argv = [&["sstem", "separate", "song.wav"][..], &flags].concat();
            assert!(Cli::try_parse_from(argv).is_err(), "{flags:?}");
        }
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
                window: None,
                aggression: None,
                tta: false,
                post_process: false,
                ..saved()
            };
            assert_eq!(merged, expected, "{flag}");
        }
    }
}
