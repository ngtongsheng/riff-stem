//! `cache dir` and `cache clear` (D13).

use std::io;
use std::path::Path;

use sstem_runtime::{Cache, Sweep};

use crate::contract::{CacheAction, CacheReport, ErrorInfo, ErrorKind, Status};

pub fn dir(cache: &Cache) -> CacheReport {
    CacheReport {
        status: Status::Ok,
        action: CacheAction::Dir,
        root: display(cache.root()),
        bytes_freed: None,
        failed_paths: Vec::new(),
        error: None,
    }
}

/// Deletes everything under the root, keeping the root itself. Files another run holds are left and listed.
pub fn clear(cache: &Cache) -> CacheReport {
    let mut sweep = Sweep::default();
    let error = match sweep.clear(cache.root()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Some(ErrorInfo::new(
            ErrorKind::Internal,
            format!("cannot read {}: {e}", cache.root().display()),
        )),
        _ if !sweep.failed.is_empty() => Some(ErrorInfo::new(
            ErrorKind::InUse,
            format!(
                "{} path(s) could not be deleted; another run may hold them",
                sweep.failed.len()
            ),
        )),
        _ => None,
    };
    CacheReport {
        status: if error.is_some() {
            Status::Failed
        } else {
            Status::Ok
        },
        action: CacheAction::Clear,
        root: display(cache.root()),
        bytes_freed: Some(sweep.freed),
        failed_paths: sweep.failed.iter().map(|p| display(p)).collect(),
        error,
    }
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::fs;

    #[cfg(windows)]
    use sstem_runtime::hidden_command;

    use super::*;

    /// uv links its managed Python with a junction on Windows and a symlink elsewhere.
    fn link_dir(target: &Path, link: &Path) {
        #[cfg(windows)]
        let made = hidden_command("cmd")
            .args(["/c", "mklink", "/J"])
            .args([link, target])
            .output()
            .unwrap()
            .status
            .success();
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(target, link).is_ok();
        assert!(made, "cannot link {}", link.display());
    }

    #[test]
    fn clear_removes_directory_links_without_following_them() {
        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("kept"), "x").unwrap();
        let root = temp.path().join("cache");
        fs::create_dir(&root).unwrap();
        link_dir(&outside, &root.join("link"));

        let report = clear(&Cache::new(&root));

        assert_eq!(report.failed_paths, Vec::<String>::new());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        assert!(outside.join("kept").is_file());
    }
}
