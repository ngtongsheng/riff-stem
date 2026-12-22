//! The command line a guided run stands for, quoted for the user's shell.

/// Whose quoting rules a command line follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// PowerShell, cmd and Git Bash.
    Windows,
    Posix,
}

impl Shell {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }

    fn quote(self, arg: &str) -> String {
        if !arg.is_empty() && arg.chars().all(is_plain) {
            return arg.to_owned();
        }
        match self {
            Self::Windows => quote_windows(arg),
            Self::Posix => format!("'{}'", arg.replace('\'', r"'\''")),
        }
    }
}

/// `riff-stem` with `args`, ready to paste.
pub fn render(args: &[String], shell: Shell) -> String {
    std::iter::once("riff-stem".to_owned())
        .chain(args.iter().map(|arg| shell.quote(arg)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Characters no shell treats specially. A backslash is not one: Git Bash drops it outside quotes.
fn is_plain(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_./:+".contains(c)
}

fn quote_windows(arg: &str) -> String {
    // PowerShell expands `$` and backticks inside double quotes, and curly double quotes end them.
    if arg.contains(['$', '`', '"', '\u{201c}', '\u{201d}', '\u{201e}']) {
        let mut quoted = String::from("'");
        for c in arg.chars() {
            quoted.push(c);
            // PowerShell reads curly single quotes as plain ones; doubling escapes each.
            if matches!(c, '\'' | '\u{2018}'..='\u{201b}') {
                quoted.push(c);
            }
        }
        quoted.push('\'');
        return quoted;
    }
    // A backslash before the closing quote would escape it, so trailing ones are doubled.
    let trailing = arg.len() - arg.trim_end_matches('\\').len();
    format!("\"{arg}{}\"", "\\".repeat(trailing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_arguments_stay_bare() {
        let args = ["separate", "a/b-1.wav", "--format", "mp3"].map(str::to_owned);
        for shell in [Shell::Windows, Shell::Posix] {
            assert_eq!(
                render(&args, shell),
                "riff-stem separate a/b-1.wav --format mp3"
            );
        }
    }

    #[test]
    fn windows_uses_double_quotes_unless_powershell_would_expand_the_text() {
        for (arg, quoted) in [
            ("", r#""""#),
            ("my song.wav", r#""my song.wav""#),
            ("C:\\Music\\a.wav", r#""C:\Music\a.wav""#),
            ("C:\\my out\\", r#""C:\my out\\""#),
            ("it's.wav", r#""it's.wav""#),
            ("https://y.be/w?v=1&t=2", r#""https://y.be/w?v=1&t=2""#),
            ("A$AP.wav", "'A$AP.wav'"),
            ("a`b.wav", "'a`b.wav'"),
            ("it's $5.wav", "'it''s $5.wav'"),
            ("say \"hi\"", "'say \"hi\"'"),
            (
                "\u{201c}don\u{2019}t\u{201d}",
                "'\u{201c}don\u{2019}\u{2019}t\u{201d}'",
            ),
        ] {
            assert_eq!(Shell::Windows.quote(arg), quoted);
        }
    }

    #[test]
    fn posix_uses_single_quotes() {
        for (arg, quoted) in [
            ("", "''"),
            ("my song.wav", "'my song.wav'"),
            ("it's.wav", r"'it'\''s.wav'"),
            ("say \"hi\"", "'say \"hi\"'"),
            ("A$AP `x`.wav", "'A$AP `x`.wav'"),
            ("*.wav", "'*.wav'"),
        ] {
            assert_eq!(Shell::Posix.quote(arg), quoted);
        }
    }
}
