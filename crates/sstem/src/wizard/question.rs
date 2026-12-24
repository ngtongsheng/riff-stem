//! One question of a guided run and the rules its reply must pass.

use std::path::{Component, Path, PathBuf};

use sstem_batch::settings;

use crate::cli::parse_aggression;
use crate::inputs::{self, Source};

/// What a question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Input,
    Out,
    Format,
    Method,
    Model,
    Overlap,
    Denoise,
    Window,
    Aggression,
    Tta,
    PostProcess,
    Keep,
    Gpu,
    Sample,
    SaveAs,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub topic: Topic,
    pub text: String,
    /// A short explanation; empty when the text says it all.
    pub hint: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A blank reply takes the default; without one the question needs a reply.
    Text {
        default: Option<String>,
        check: Check,
    },
    Choice {
        choices: Vec<Choice>,
        /// The `value` of the default choice.
        default: String,
        /// Long enough a list to type a filter for.
        filterable: bool,
    },
    Confirm {
        default: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// What the reply holds.
    pub value: String,
    pub label: String,
    pub hint: String,
}

/// One answer, of the same kind as its question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Text(String),
    /// The `value` of the picked [`Choice`].
    Choice(String),
    Confirm(bool),
}

/// The rule for a text reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// One file, glob or URL; a bare name is also looked up in `last_dir`.
    Input {
        last_dir: Option<PathBuf>,
    },
    Folder,
    Overlap,
    Aggression,
    /// The name of a saved setting; blank means not saved.
    SettingsName,
}

impl Question {
    /// What accepting the question unchanged replies; `None` when it needs an answer.
    pub fn default_reply(&self) -> Option<Reply> {
        match &self.kind {
            Kind::Text { default, .. } => default.clone().map(Reply::Text),
            Kind::Choice { default, .. } => Some(Reply::Choice(default.clone())),
            Kind::Confirm { default } => Some(Reply::Confirm(*default)),
        }
    }

    /// The reply as the run uses it, or why it cannot be used.
    pub fn accept(&self, reply: Reply) -> Result<Reply, String> {
        match (&self.kind, reply) {
            (Kind::Text { default, check }, Reply::Text(text)) => {
                let text = match default {
                    Some(default) if text.trim().is_empty() => default,
                    _ => &text,
                };
                check.apply(text).map(Reply::Text)
            }
            (Kind::Choice { choices, .. }, Reply::Choice(value))
                if choices.iter().any(|choice| choice.value == value) =>
            {
                Ok(Reply::Choice(value))
            }
            (Kind::Confirm { .. }, Reply::Confirm(yes)) => Ok(Reply::Confirm(yes)),
            (Kind::Text { .. }, _) => Err("type an answer".to_owned()),
            (Kind::Choice { .. }, _) => Err("pick one of the choices".to_owned()),
            (Kind::Confirm { .. }, _) => Err("answer yes or no".to_owned()),
        }
    }
}

impl Check {
    fn apply(&self, text: &str) -> Result<String, String> {
        let text = text.trim();
        match self {
            Self::Input { last_dir } => input(unquoted(text), last_dir.as_deref()),
            Self::Folder => match unquoted(text) {
                "" => Err("type a folder".to_owned()),
                folder => Ok(folder.to_owned()),
            },
            Self::Overlap => {
                let overlap: f64 = text
                    .parse()
                    .map_err(|_| format!("`{text}` is not a number, such as 0.25"))?;
                sstem_core::check_overlap(overlap).map_err(|e| e.to_string())?;
                Ok(overlap.to_string())
            }
            Self::Aggression => parse_aggression(text).map(|aggression| aggression.to_string()),
            Self::SettingsName if text.is_empty() => Ok(String::new()),
            Self::SettingsName => settings::parse_name(text),
        }
    }
}

/// Without one pair of surrounding quotes, which drag and drop adds.
fn unquoted(text: &str) -> &str {
    ['"', '\'']
        .iter()
        .find_map(|&quote| text.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(text)
        .trim()
}

fn input(text: &str, last_dir: Option<&Path>) -> Result<String, String> {
    match text {
        "" => return Err("type a file, a glob or a URL".to_owned()),
        "-" => return Err("stdin cannot be used here; type a file, a glob or a URL".to_owned()),
        _ => {}
    }
    let Err(reason) = usable(text) else {
        // A leading dash would read as a flag.
        return Ok(if text.starts_with('-') {
            format!("./{text}")
        } else {
            text.to_owned()
        });
    };
    let found = last_dir
        .filter(|_| is_bare(text))
        .and_then(|dir| in_folder(dir, text));
    found.ok_or(reason)
}

/// Whether `arg` names at least one input.
fn usable(arg: &str) -> Result<(), String> {
    for input in inputs::expand(&[arg.to_owned()]) {
        match input.source {
            Source::Url => {}
            Source::Stdin => return Err("stdin cannot be used here".to_owned()),
            Source::Invalid(reason) => return Err(reason),
            Source::File(path) if path.is_dir() => {
                return Err(format!(
                    "`{arg}` is a folder; type a file, or a glob such as `*.mp3` for several"
                ));
            }
            Source::File(path) if !path.is_file() => return Err(format!("no file `{arg}`")),
            Source::File(_) => {}
        }
    }
    Ok(())
}

/// A file name or glob without any folder.
fn is_bare(text: &str) -> bool {
    let mut parts = Path::new(text).components();
    matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none()
}

fn in_folder(dir: &Path, name: &str) -> Option<String> {
    // Glob characters in the folder's own name are literal, so a glob needs them escaped.
    let escaped = PathBuf::from(glob::Pattern::escape(&dir.display().to_string()));
    [dir.join(name), escaped.join(name)]
        .iter()
        .map(|path| path.display().to_string())
        .find(|path| usable(path).is_ok())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn an_input_is_a_file_a_glob_or_a_url() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("my song.wav").display().to_string();
        fs::write(&file, b"").unwrap();
        let glob = dir.path().join("*.wav").display().to_string();
        for (typed, used) in [
            (file.clone(), &file),
            (format!(" \"{file}\" "), &file),
            (format!("'{file}'"), &file),
            (glob.clone(), &glob),
            ("https://y.be/x".to_owned(), &"https://y.be/x".to_owned()),
        ] {
            let check = Check::Input { last_dir: None };
            assert_eq!(check.apply(&typed).as_ref(), Ok(used), "{typed}");
        }
    }

    #[test]
    fn an_unusable_input_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().display().to_string();
        let missing = dir.path().join("missing.wav").display().to_string();
        let no_match = dir.path().join("*.flac").display().to_string();
        for (typed, reason) in [
            ("  ", "type a file"),
            ("\"\"", "type a file"),
            ("-", "stdin"),
            (&folder, "is a folder"),
            (&missing, "no file"),
            (&no_match, "no file matches"),
        ] {
            let error = Check::Input { last_dir: None }.apply(typed).unwrap_err();
            assert!(error.contains(reason), "{typed}: {error}");
        }
    }

    #[test]
    fn a_bare_name_is_looked_up_in_the_last_folder() {
        let dir = tempfile::tempdir().unwrap();
        let last = dir.path().join("live [2024]");
        fs::create_dir(&last).unwrap();
        fs::write(last.join("wizard-song.wav"), b"").unwrap();
        let check = Check::Input {
            last_dir: Some(last.clone()),
        };
        let found = last.join("wizard-song.wav").display().to_string();
        assert_eq!(check.apply("wizard-song.wav"), Ok(found.clone()));
        let glob = check.apply("wizard-*.wav").unwrap();
        assert_eq!(
            inputs::expand(&[glob])[0].source,
            Source::File(found.into())
        );

        assert!(check.apply("wizard-other.wav").is_err());
        assert!(check.apply("sub/wizard-song.wav").is_err());
    }

    #[test]
    fn an_aggression_is_a_whole_number_in_range() {
        assert_eq!(Check::Aggression.apply(" -05 "), Ok("-5".to_owned()));
        for bad in ["101", "-101", "2.5", "high", ""] {
            assert!(Check::Aggression.apply(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_overlap_is_a_number_in_range() {
        assert_eq!(Check::Overlap.apply(" 0.50 "), Ok("0.5".to_owned()));
        for bad in ["1", "-0.1", "NaN", "half", "0,5"] {
            assert!(Check::Overlap.apply(bad).is_err(), "{bad}");
        }
    }
}
