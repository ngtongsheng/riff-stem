//! What is asked of a path the user names, and how it is refused.

use std::path::Path;
use std::{fs, io};

/// A relative folder would depend on where the app was started.
pub fn require_full(folder: &Path) -> Result<(), String> {
    if folder.is_absolute() {
        Ok(())
    } else {
        Err(format!("{} is not a full folder path", folder.display()))
    }
}

pub fn cannot_use(folder: &Path, error: &io::Error) -> String {
    format!("cannot use {}: {error}", folder.display())
}

/// Whether both paths lead to one file or folder that is there.
pub fn same_place(one: &Path, other: &Path) -> bool {
    matches!(
        (fs::canonicalize(one), fs::canonicalize(other)),
        (Ok(one), Ok(other)) if one == other
    )
}
