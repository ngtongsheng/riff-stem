//! Where a song's stems go (D7): `<Save to>/<song>/<song>.<stem>.flac`, the sidecar beside them.

use std::path::Path;

use sstem_batch::{Target, recorded_input, sanitize};

/// The song's own folder under `save_to`: `<title>`, or `<title> (2)` and so on when that one holds the stems of
/// another input. A sample gets `<title>.sample`, so it never replaces the full song. `sha256` is the input's hash.
pub fn place(save_to: &Path, title: &str, sha256: &str, sample: bool) -> Target {
    let title = sanitize::base_name(title);
    let mut number = 1;
    loop {
        let mut base = title.clone();
        if number > 1 {
            base += &format!(" ({number})");
        }
        if sample {
            base += ".sample";
        }
        let dir = save_to.join(&base);
        if recorded_input(&dir, &base).is_none_or(|owner| owner == sha256) {
            return Target { dir, base };
        }
        number += 1;
    }
}
