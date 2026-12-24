//! Bare `sstem`: who gets prompted, the command the answers stand for and the folders it remembers (D1, D6).

use std::path::{Path, PathBuf};

use clap::Parser;
use sstem_batch::settings::{self, Settings};
use sstem_runtime::Registry;

use crate::cli::{Cli, Command, SeparateArgs};
use crate::contract::{ErrorInfo, ErrorKind};
use crate::exit;
use crate::wizard::{self, Context, Shell};

/// Prompts need a person: every stream on a terminal and no `--json` (D1).
pub fn interactive(stdin_tty: bool, stdout_tty: bool, stderr_tty: bool, json: bool) -> bool {
    stdin_tty && stdout_tty && stderr_tty && !json
}

/// Asks the questions, prints the command they make and returns its arguments.
pub fn ask(interactive: bool) -> Result<Box<SeparateArgs>, ErrorInfo> {
    if !interactive {
        return Err(ErrorInfo::new(
            ErrorKind::Input,
            "no command, and prompts need a terminal; run `sstem separate <INPUTS>...` (see `sstem --help`)",
        ));
    }
    let registry = Registry::embedded().map_err(|e| exit::runtime_error(&e))?;
    let path = settings::file_path().map_err(|e| exit::batch_error(&e));
    // Read before the questions: an unreadable file stops here instead of being replaced afterwards.
    let saved = match &path {
        Ok(path) => settings::load(path).map_err(|e| exit::batch_error(&e))?,
        Err(_) => Settings::default(),
    };
    let answers = wizard::prompt(&Context {
        registry: &registry,
        last_input_dir: saved.last_input_dir.as_deref(),
        last_output_dir: saved.last_output_dir.as_deref(),
    })?;
    wizard::show_command(&wizard::render(&answers, Shell::current()));
    let args = parse(&answers)?;
    if let Err(error) = path.and_then(|path| remember(&path, &args)) {
        wizard::warn(&error.message);
    }
    Ok(args)
}

fn parse(answers: &[String]) -> Result<Box<SeparateArgs>, ErrorInfo> {
    let argv = std::iter::once("sstem").chain(answers.iter().map(String::as_str));
    match Cli::try_parse_from(argv).map(|cli| cli.command) {
        Ok(Some(Command::Separate(args))) => Ok(args),
        other => Err(ErrorInfo::new(
            ErrorKind::Internal,
            format!("the answers are not a `separate` command: {other:?}"),
        )),
    }
}

/// Stores the run's input and output folders for the next guided run.
fn remember(path: &Path, args: &SeparateArgs) -> Result<(), ErrorInfo> {
    let mut settings = settings::load(path).map_err(|e| exit::batch_error(&e))?;
    if let Some(dir) = args.inputs.first().and_then(|input| input_folder(input)) {
        settings.last_input_dir = Some(dir);
    }
    if let Ok(dir) = std::path::absolute(args.out.as_deref().unwrap_or(Path::new("."))) {
        settings.last_output_dir = Some(dir);
    }
    settings::save(path, &settings).map_err(|e| exit::batch_error(&e))
}

/// The folder of a file or glob; `None` for a URL, which names none.
fn input_folder(input: &str) -> Option<PathBuf> {
    let parent = Path::new(input).parent()?;
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    std::path::absolute(parent).ok().filter(|dir| dir.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_terminals_without_json_are_prompted() {
        for bits in 0..16_u8 {
            let [stdin, stdout, stderr, json] = [1, 2, 4, 8].map(|bit| bits & bit != 0);
            assert_eq!(
                interactive(stdin, stdout, stderr, json),
                stdin && stdout && stderr && !json,
                "stdin {stdin}, stdout {stdout}, stderr {stderr}, json {json}"
            );
        }
    }

    #[test]
    fn only_a_file_or_a_glob_has_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_path_buf();
        for name in ["song.wav", "*.wav"] {
            let input = folder.join(name).display().to_string();
            assert_eq!(input_folder(&input), Some(folder.clone()), "{input}");
        }
        assert_eq!(input_folder("song.wav"), std::env::current_dir().ok());
        assert_eq!(input_folder("https://example.com/watch?v=1"), None);
    }
}
