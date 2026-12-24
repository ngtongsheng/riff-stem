//! Turns the `separate` arguments into inputs (D7) and hands out output base names (D10).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Stdin,
    /// The URL is the input's `arg`.
    Url,
    File(PathBuf),
    /// An argument that names no input; the message says why.
    Invalid(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// What the result reports: the argument as given, or the matched path for a glob.
    pub arg: String,
    pub source: Source,
}

/// Inputs in argument order, globs expanded in place, duplicates dropped.
pub fn expand(args: &[String]) -> Vec<Input> {
    let mut seen = HashSet::new();
    let mut inputs = Vec::new();
    for input in args.iter().flat_map(|arg| classify(arg)) {
        let key = match &input.source {
            // Two spellings of one file are one input.
            Source::File(path) => fs::canonicalize(path).unwrap_or_else(|_| path.clone()),
            _ => PathBuf::from(&input.arg),
        };
        if seen.insert((std::mem::discriminant(&input.source), key)) {
            inputs.push(input);
        }
    }
    inputs
}

fn classify(arg: &str) -> Vec<Input> {
    let one = |source| {
        vec![Input {
            arg: arg.to_owned(),
            source,
        }]
    };
    if arg == "-" {
        return one(Source::Stdin);
    }
    if is_url(arg) {
        return one(Source::Url);
    }
    if !arg.contains(['*', '?', '[']) || Path::new(arg).exists() {
        return one(Source::File(PathBuf::from(arg)));
    }
    let paths = match glob::glob(arg) {
        Ok(paths) => paths,
        Err(e) => return one(Source::Invalid(format!("invalid glob `{arg}`: {e}"))),
    };
    let mut matches = Vec::new();
    for path in paths {
        match path {
            Ok(path) if path.is_file() => matches.push(Input {
                arg: path.display().to_string(),
                source: Source::File(path),
            }),
            Ok(_) => {}
            Err(e) => return one(Source::Invalid(format!("cannot expand `{arg}`: {e}"))),
        }
    }
    if matches.is_empty() {
        return one(Source::Invalid(format!("no file matches `{arg}`")));
    }
    matches
}

fn is_url(arg: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        arg.get(..scheme.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(scheme))
    })
}

/// Base names taken so far in one batch.
#[derive(Debug, Default)]
pub struct BaseNames {
    /// Lowercased: Windows and macOS file systems ignore case.
    taken: HashSet<String>,
}

impl BaseNames {
    /// `name`, or the first of `name (2)`, `name (3)`, ... that no earlier input took.
    pub fn claim(&mut self, name: &str) -> String {
        let mut candidate = name.to_owned();
        let mut n = 1;
        while !self.taken.insert(candidate.to_lowercase()) {
            n += 1;
            candidate = format!("{name} ({n})");
        }
        candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(args: &[&str]) -> Vec<String> {
        args.iter().map(|&a| a.to_owned()).collect()
    }

    fn sources(inputs: Vec<Input>) -> Vec<Source> {
        inputs.into_iter().map(|i| i.source).collect()
    }

    #[test]
    fn stdin_urls_and_files_keep_their_order() {
        let inputs = expand(&args(&["b.wav", "-", "HTTPS://example.com/x?v=1", "a.wav"]));
        assert_eq!(
            sources(inputs),
            [
                Source::File("b.wav".into()),
                Source::Stdin,
                Source::Url,
                Source::File("a.wav".into()),
            ]
        );
    }

    #[test]
    fn duplicates_are_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.wav");
        fs::write(&file, b"").unwrap();
        let plain = file.display().to_string();
        let dotted = dir.path().join(".").join("a.wav").display().to_string();
        let inputs = expand(&args(&[&plain, "-", &dotted, "-"]));
        assert_eq!(sources(inputs), [Source::File(file), Source::Stdin]);
    }

    #[test]
    fn a_glob_expands_to_its_files_sorted() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.wav", "a.wav", "c.txt"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        fs::create_dir(dir.path().join("d.wav")).unwrap();
        let pattern = dir.path().join("*.wav").display().to_string();
        assert_eq!(
            sources(expand(&[pattern])),
            [
                Source::File(dir.path().join("a.wav")),
                Source::File(dir.path().join("b.wav")),
            ]
        );
    }

    #[test]
    fn a_glob_with_no_match_is_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let pattern = dir.path().join("*.flac").display().to_string();
        let inputs = expand(std::slice::from_ref(&pattern));
        assert_eq!(inputs[0].arg, pattern);
        assert!(matches!(inputs[0].source, Source::Invalid(_)));
    }

    #[test]
    fn an_existing_path_with_glob_characters_is_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song [live].wav");
        fs::write(&file, b"").unwrap();
        let inputs = expand(&[file.display().to_string()]);
        assert_eq!(sources(inputs), [Source::File(file)]);
    }

    #[test]
    fn later_base_names_get_a_suffix() {
        let mut names = BaseNames::default();
        assert_eq!(names.claim("song"), "song");
        assert_eq!(names.claim("Song"), "Song (2)");
        assert_eq!(names.claim("song"), "song (3)");
        assert_eq!(names.claim("other"), "other");
    }

    #[test]
    fn a_suffix_already_taken_is_skipped() {
        let mut names = BaseNames::default();
        assert_eq!(names.claim("song (2)"), "song (2)");
        assert_eq!(names.claim("song"), "song");
        assert_eq!(names.claim("song"), "song (3)");
    }
}
