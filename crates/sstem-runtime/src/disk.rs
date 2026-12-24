//! What a cache holds on disk: sizes per part, and deletes that never follow a link.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Cache;

/// Between a part's name and the digits in the name it has while being deleted.
const ASIDE: &str = ".deleting-";

/// The folders of a cache that hold what can be fetched or made again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePart {
    Models,
    Ort,
    Cuda,
    Tools,
}

impl CachePart {
    const ALL: [Self; 4] = [Self::Models, Self::Ort, Self::Cuda, Self::Tools];

    fn dir(self, cache: &Cache) -> PathBuf {
        match self {
            Self::Models => cache.models(),
            Self::Ort => cache.ort(),
            Self::Cuda => cache.cuda(),
            Self::Tools => cache.tools(),
        }
    }
}

/// Bytes per part. A missing folder is 0, and so is a link in a folder's place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheSizes {
    pub models: u64,
    /// ONNX Runtime and the CUDA libraries.
    pub runtime: u64,
    pub tools: u64,
}

/// What [`Cache::clear_parts`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cleared {
    pub bytes_freed: u64,
    /// Still whole and in their place, because something in them is in use.
    pub kept: Vec<CachePart>,
}

impl Cache {
    pub fn sizes(&self) -> CacheSizes {
        let size = |part: CachePart| {
            let dir = part.dir(self);
            match fs::symlink_metadata(&dir) {
                Ok(meta) if meta.is_dir() => bytes_under(&dir),
                _ => 0,
            }
        };
        CacheSizes {
            models: size(CachePart::Models),
            runtime: size(CachePart::Ort) + size(CachePart::Cuda),
            tools: size(CachePart::Tools),
        }
    }

    /// Deletes the [`CachePart`]s and nothing else under the root. A part is renamed before its files are deleted, so
    /// it is never left half there; what cannot be deleted after the rename goes with a later call.
    pub fn clear_parts(&self) -> Cleared {
        let mut sweep = Sweep::default();
        let asides: Vec<(CachePart, PathBuf, String)> = CachePart::ALL
            .into_iter()
            .filter_map(|part| {
                let dir = part.dir(self);
                let name = dir.file_name()?.to_string_lossy().into_owned();
                Some((part, dir, format!("{name}{ASIDE}")))
            })
            .collect();
        // What an earlier call renamed and could not delete.
        if let Ok(entries) = fs::read_dir(self.root()) {
            for entry in entries.filter_map(io::Result::ok) {
                let name = entry.file_name().to_string_lossy().into_owned();
                let left_over = asides.iter().any(|(_, _, prefix)| {
                    name.strip_prefix(prefix.as_str()).is_some_and(|stamp| {
                        !stamp.is_empty() && stamp.bytes().all(|b| b.is_ascii_digit())
                    })
                });
                if left_over {
                    sweep.remove(&entry.path());
                }
            }
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let mut kept = Vec::new();
        for (part, dir, prefix) in asides {
            match fs::symlink_metadata(&dir) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                // A file by a part's name is not one of ours.
                Ok(meta) if meta.is_file() => continue,
                _ => {}
            }
            if holds_loaded_file(&dir) {
                kept.push(part);
                continue;
            }
            let aside = dir.with_file_name(format!("{prefix}{stamp}"));
            match fs::rename(&dir, &aside) {
                Ok(()) => sweep.remove(&aside),
                Err(_) => kept.push(part),
            }
        }
        Cleared {
            bytes_freed: sweep.freed,
            kept,
        }
    }
}

/// Whether a program or library under `dir` is loaded. Windows renames a folder with one in it, but does not delete the
/// file, so the rename alone does not tell.
#[cfg(windows)]
fn holds_loaded_file(dir: &Path) -> bool {
    /// What opening a loaded file for writing fails with.
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(io::Result::ok).any(|entry| {
        let path = entry.path();
        // Of the entry itself: a link is not followed.
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => holds_loaded_file(&path),
            Ok(kind) if kind.is_file() => {
                let loadable = path.extension().is_some_and(|extension| {
                    ["dll", "exe", "pyd"]
                        .iter()
                        .any(|e| extension.eq_ignore_ascii_case(e))
                });
                loadable
                    && fs::OpenOptions::new()
                        .write(true)
                        .open(&path)
                        .is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION))
            }
            _ => false,
        }
    })
}

/// Elsewhere a loaded file can be deleted.
#[cfg(not(windows))]
fn holds_loaded_file(_dir: &Path) -> bool {
    false
}

/// Size of the files under `dir`; links are not followed and unreadable entries count as nothing.
pub fn bytes_under(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(io::Result::ok)
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_symlink() => 0,
            Ok(meta) if meta.is_dir() => bytes_under(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// A delete that goes on past what it cannot remove.
#[derive(Debug, Default)]
pub struct Sweep {
    pub freed: u64,
    pub failed: Vec<PathBuf>,
}

impl Sweep {
    /// Empties `dir`. Only reading `dir` itself is an error; anything below that fails is recorded and skipped.
    pub fn clear(&mut self, dir: &Path) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            match entry {
                Ok(entry) => self.remove(&entry.path()),
                Err(_) => self.failed.push(dir.to_path_buf()),
            }
        }
        Ok(())
    }

    fn remove(&mut self, path: &Path) {
        // symlink_metadata: a link is deleted, never followed.
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_dir() => self.remove_dir(path),
            // Windows removes a directory link, such as uv's Python junction, only as a directory.
            Ok(meta) => {
                match fs::remove_file(path).or_else(|e| fs::remove_dir(path).map_err(|_| e)) {
                    Ok(()) => self.freed += meta.len(),
                    Err(_) => self.failed.push(path.to_path_buf()),
                }
            }
            Err(_) => self.failed.push(path.to_path_buf()),
        }
    }

    fn remove_dir(&mut self, dir: &Path) {
        let before = self.failed.len();
        // A directory still holding an entry that failed is not listed again; the entry already is.
        let failed = match self.clear(dir) {
            Err(_) => true,
            Ok(()) => self.failed.len() == before && fs::remove_dir(dir).is_err(),
        };
        if failed {
            self.failed.push(dir.to_path_buf());
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use crate::hidden_command;

    use super::*;

    fn put(root: &Path, file: &str, bytes: usize) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; bytes]).unwrap();
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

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
    fn sizes_are_per_part_and_a_missing_folder_is_zero() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        put(root, "models/a/a.onnx", 3);
        put(root, "ort/set/lib", 5);
        put(root, "cuda/set/lib", 7);
        put(root, "other/file", 100);

        let sizes = Cache::new(root).sizes();

        assert_eq!(
            sizes,
            CacheSizes {
                models: 3,
                runtime: 12,
                tools: 0
            }
        );
        assert_eq!(Cache::new(root.join("none")).sizes(), CacheSizes::default());
    }

    #[test]
    fn clearing_takes_the_parts_and_what_was_left_of_them_and_nothing_else() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        for file in [
            "models/a/a.onnx",
            "ort/set/lib",
            "cuda/set/lib",
            "tools/yt-dlp/yt-dlp",
            "ort.deleting-123/lib",
            "locks/cpu.lock",
            "notes.txt",
            "other/file",
            "tools.deleting-mine/file",
        ] {
            put(root, file, 2);
        }

        let cleared = Cache::new(root).clear_parts();

        assert_eq!(
            cleared,
            Cleared {
                bytes_freed: 10,
                kept: Vec::new()
            }
        );
        assert_eq!(
            names(root),
            ["locks", "notes.txt", "other", "tools.deleting-mine"]
        );
        assert!(root.join("locks/cpu.lock").is_file());
    }

    #[test]
    fn clearing_deletes_a_link_and_never_its_target() {
        let temp = tempfile::tempdir().unwrap();
        let outside = temp.path().join("outside");
        put(&outside, "kept", 4);
        let root = temp.path().join("cache");
        fs::create_dir_all(root.join("tools")).unwrap();
        link_dir(&outside, &root.join("tools").join("link"));
        link_dir(&outside, &root.join("models"));
        let cache = Cache::new(&root);
        assert_eq!(cache.sizes(), CacheSizes::default());

        let cleared = cache.clear_parts();

        assert_eq!(cleared.kept, []);
        assert_eq!(names(&root), Vec::<String>::new());
        assert!(outside.join("kept").is_file());
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_that_cannot_be_renamed_stays_whole_and_is_named() {
        use std::os::windows::fs::OpenOptionsExt;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        put(root, "models/a/held", 2);
        put(root, "models/b/free", 2);
        put(root, "ort/set/lib", 2);
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("models/a/held"))
            .unwrap();

        let cleared = Cache::new(root).clear_parts();
        drop(held);

        assert_eq!(cleared.kept, [CachePart::Models]);
        assert_eq!(cleared.bytes_freed, 2);
        assert_eq!(names(root), ["models"]);
        assert!(root.join("models/a/held").is_file());
        assert!(root.join("models/b/free").is_file());
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_with_a_running_program_stays_whole_and_is_named() {
        use std::process::Stdio;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        put(root, "tools/data", 2);
        let program = root.join("tools/bin/cmd.exe");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        fs::copy(system.join("System32/cmd.exe"), &program).unwrap();
        // Waits for input until it is killed.
        let mut child = hidden_command(&program)
            .current_dir(temp.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let cache = Cache::new(root);

        let cleared = cache.clear_parts();
        let whole = program.is_file() && root.join("tools/data").is_file();
        child.kill().unwrap();
        child.wait().unwrap();

        assert_eq!(cleared.kept, [CachePart::Tools]);
        assert!(whole);
        assert_eq!(cache.clear_parts().kept, []);
        assert_eq!(names(root), Vec::<String>::new());
    }
}
