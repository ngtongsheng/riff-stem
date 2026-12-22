//! Draws the questions with cliclack, on stderr (P7, D8).

use std::fs;
use std::io::{self, Write};
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use super::question::{Check, Kind, Question, Reply};
use super::state::{Context, flag};
use super::{Shell, render};
use crate::contract::{ErrorInfo, ErrorKind};

/// Rows of a filterable list and of path suggestions, so neither scrolls the question away.
const MAX_ROWS: usize = 8;

/// Asks every question and returns the arguments after `riff-stem`. Esc or Ctrl-C is `cancelled` (D8).
pub fn prompt(context: &Context<'_>) -> Result<Vec<String>, ErrorInfo> {
    cliclack::intro("riff-stem")
        .and_then(|()| super::run(context, ask))
        .map_err(|e| failed(&e))
}

/// Ends the questions with the command they make, on a line of its own so it pastes cleanly.
pub fn show_command(command: &str) {
    // Losing this text must not stop a run that is fully described.
    let _ = cliclack::outro("The same run as a command:")
        .and_then(|()| writeln!(io::stderr(), "{command}"));
}

pub fn warn(message: &str) {
    // Advisory: a closed stderr must not stop the run.
    let _ = cliclack::log::warning(message);
}

/// How to run the saved settings again.
pub fn reuse_hint(name: &str) {
    let mut args = vec!["separate".to_owned()];
    args.extend(flag("--settings", name));
    let command = render(&args, Shell::current());
    // Advisory: the run is over and its result is already printed.
    let _ = writeln!(
        io::stderr(),
        "Reuse these settings with:\n{command} <INPUTS>..."
    );
}

fn failed(error: &io::Error) -> ErrorInfo {
    if error.kind() == io::ErrorKind::Interrupted {
        // The cancelled prompt already drew its own cancel line.
        return ErrorInfo::new(ErrorKind::Cancelled, "cancelled at a prompt");
    }
    ErrorInfo::new(
        ErrorKind::Input,
        format!("cannot prompt: {error}; run `riff-stem separate <INPUTS>...`"),
    )
}

fn ask(question: &Question, rejected: Option<&str>) -> io::Result<Reply> {
    if let Some(reason) = rejected {
        cliclack::log::warning(reason)?;
    }
    let title = if question.hint.is_empty() {
        question.text.clone()
    } else {
        format!("{}\n{}", question.text, question.hint)
    };
    match &question.kind {
        Kind::Text { default, check } => {
            let mut input = cliclack::input(title);
            match default.as_deref() {
                // A blank reply is an answer of its own.
                Some("") => input = input.required(false),
                Some(default) => input = input.default_input(default),
                None => {}
            }
            if let Check::Input { last_dir } = check {
                let last_dir = last_dir.clone();
                input = input.autocomplete(move |typed: &str| paths(typed, last_dir.as_deref()));
            }
            input.interact().map(Reply::Text)
        }
        Kind::Choice {
            choices,
            default,
            filterable,
        } => {
            let mut select = cliclack::select(title).initial_value(default.clone());
            for choice in choices {
                select = select.item(choice.value.clone(), &choice.label, &choice.hint);
            }
            if *filterable {
                select = select.filter_mode().max_rows(MAX_ROWS);
            }
            select.interact().map(Reply::Choice)
        }
        Kind::Confirm { default } => cliclack::confirm(title)
            .initial_value(*default)
            .interact()
            .map(Reply::Confirm),
    }
}

/// Paths that continue `typed`. A bare name is completed in `last_dir`, as a full path.
fn paths(typed: &str, last_dir: Option<&Path>) -> Vec<String> {
    let cut = typed.rfind(std::path::is_separator).map_or(0, |i| i + 1);
    let (folder, prefix) = typed.split_at(cut);
    let last_dir = last_dir.filter(|_| folder.is_empty());
    let dir = match last_dir {
        Some(dir) => dir.to_path_buf(),
        None if folder.is_empty() => PathBuf::from("."),
        None => PathBuf::from(folder),
    };
    // A URL or a half-typed folder has nothing to complete.
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let prefix = prefix.to_lowercase();
    let mut found: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !name.to_lowercase().starts_with(&prefix) {
                return None;
            }
            let mut path = match last_dir {
                Some(dir) => dir.join(&name).display().to_string(),
                None => format!("{folder}{name}"),
            };
            if entry.path().is_dir() {
                path.push(MAIN_SEPARATOR);
            }
            Some(path)
        })
        .collect();
    found.sort();
    found.truncate(MAX_ROWS);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_continue_the_typed_text_or_start_in_the_last_folder() {
        let dir = tempfile::tempdir().unwrap();
        let last = dir.path();
        fs::write(last.join("Song.wav"), b"").unwrap();
        fs::create_dir(last.join("sets")).unwrap();
        fs::write(last.join("sets").join("one.wav"), b"").unwrap();
        let full = |name: &str| last.join(name).display().to_string();

        assert_eq!(
            paths("s", Some(last)),
            [
                full("Song.wav"),
                format!("{}{MAIN_SEPARATOR}", full("sets"))
            ]
        );
        let typed = format!("{}{MAIN_SEPARATOR}o", full("sets"));
        let one = format!("{}{MAIN_SEPARATOR}one.wav", full("sets"));
        assert_eq!(paths(&typed, None), [one]);
        assert!(paths("https://example.com/s", Some(last)).is_empty());
    }
}
