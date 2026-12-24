//! The folder that holds the models, the runtime and the tools: which one it is, what it takes on disk, and changing,
//! opening and clearing it.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, path};

use serde::Serialize;
use sstem_runtime::{Cache, CachePart, Cleared};
use tauri::State;

use crate::cache_use::CacheGate;
use crate::queue::Queue;

/// What the app calls a cache folder inside a folder the user picks (D4).
const NAME: &str = "sstem";

/// Settled once, at start (D3): ONNX Runtime loads from one path per process, and a fixed folder cannot race with a
/// run. Another choice counts from the next start.
#[derive(Debug, Clone)]
pub struct CacheFolder {
    cache: Cache,
    /// The folder of an app without a choice.
    default: PathBuf,
    /// `SSTEM_CACHE` names the folder, whatever was chosen.
    fixed: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    folder: PathBuf,
    /// The folder from the next start on, when it is another one.
    next_folder: Option<PathBuf>,
    models_bytes: u64,
    runtime_bytes: u64,
    tools_bytes: u64,
}

/// The parts as the window shows them (D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShownPart {
    Models,
    Runtime,
    Tools,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearedCache {
    bytes_freed: u64,
    /// What stayed, whole, because it is in use.
    kept: Vec<ShownPart>,
}

impl CacheFolder {
    pub fn settle(chosen: Option<PathBuf>) -> sstem_runtime::Result<Self> {
        let fixed = env::var_os("SSTEM_CACHE").is_some_and(|folder| !folder.is_empty());
        Ok(Self::of(Cache::from_env()?.root(), fixed, chosen))
    }

    /// `from_env` is the folder of `SSTEM_CACHE` when `fixed`, else the platform's.
    fn of(from_env: &Path, fixed: bool, chosen: Option<PathBuf>) -> Self {
        // `SSTEM_CACHE` may be relative, which Explorer would not find.
        let default = path::absolute(from_env).unwrap_or_else(|_| from_env.to_owned());
        let folder = chosen.filter(|_| !fixed).unwrap_or_else(|| default.clone());
        Self {
            cache: Cache::new(folder),
            default,
            fixed,
        }
    }

    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    /// `chosen` is what `app.json` holds now.
    fn next(&self, chosen: Option<PathBuf>) -> Option<PathBuf> {
        let next = chosen.unwrap_or_else(|| self.default.clone());
        (!self.fixed && !same_folder(&next, self.cache.root())).then_some(next)
    }

    fn info(&self, chosen: Option<PathBuf>) -> CacheInfo {
        let sizes = self.cache.sizes();
        CacheInfo {
            folder: self.cache.root().to_owned(),
            next_folder: self.next(chosen),
            models_bytes: sizes.models,
            runtime_bytes: sizes.runtime,
            tools_bytes: sizes.tools,
        }
    }

    /// What `app.json` is to hold for the picked folder, once that is known to work; `None` for the default.
    fn choose(&self, picked: &Path) -> Result<Option<PathBuf>, String> {
        if self.fixed {
            return Err(
                "SSTEM_CACHE sets the cache folder, so it cannot be changed here".to_owned(),
            );
        }
        if !picked.is_absolute() {
            return Err(format!("{} is not a full folder path", picked.display()));
        }
        let mut folder = cache_folder_in(picked);
        if same_folder(&folder, self.cache.root()) {
            folder = self.cache.root().to_owned();
        } else {
            if !same_folder(&folder, &self.default) {
                refuse_foreign(&folder)?;
            }
            make_writable(&folder).map_err(|e| cannot_use(&folder, &e))?;
        }
        Ok((!same_folder(&folder, &self.default)).then_some(folder))
    }
}

/// The picked folder itself only when it is a cache by its name: a cache never shares a folder with the user's own
/// files (D4).
fn cache_folder_in(picked: &Path) -> PathBuf {
    match picked.file_name() {
        Some(name) if name.eq_ignore_ascii_case(NAME) => picked.to_owned(),
        _ => picked.join(NAME),
    }
}

/// Another folder of that name, such as a checkout of this project, can hold a `tools` that is not ours to clear.
fn refuse_foreign(folder: &Path) -> Result<(), String> {
    let entries = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(|e| cannot_use(folder, &e))?,
    };
    let cache = Cache::new("");
    let ours = [
        cache.models(),
        cache.ort(),
        cache.cuda(),
        cache.tools(),
        cache.locks(),
    ];
    for entry in entries {
        let name = entry.map_err(|e| cannot_use(folder, &e))?.file_name();
        // "ort.deleting-123" is left of an earlier clear.
        let part = name.to_string_lossy();
        let part = part.split(".deleting-").next().unwrap_or_default();
        if !ours.iter().any(|dir| dir == Path::new(part)) {
            return Err(format!(
                "{} holds other files, such as {}. Choose another folder",
                folder.display(),
                name.display()
            ));
        }
    }
    Ok(())
}

fn make_writable(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let probe = folder.join(format!(".write-test-{}", std::process::id()));
    File::create(&probe)?;
    fs::remove_file(&probe)
}

fn cannot_use(folder: &Path, error: &io::Error) -> String {
    format!("cannot use {}: {error}", folder.display())
}

/// Windows paths ignore case, and one folder can have several paths.
fn same_folder(one: &Path, other: &Path) -> bool {
    one.as_os_str().eq_ignore_ascii_case(other)
        || matches!(
            (fs::canonicalize(one), fs::canonicalize(other)),
            (Ok(one), Ok(other)) if one == other
        )
}

impl From<Cleared> for ClearedCache {
    fn from(cleared: Cleared) -> Self {
        let mut kept: Vec<ShownPart> = cleared
            .kept
            .into_iter()
            .map(|part| match part {
                CachePart::Models => ShownPart::Models,
                CachePart::Ort | CachePart::Cuda => ShownPart::Runtime,
                CachePart::Tools => ShownPart::Tools,
            })
            .collect();
        kept.dedup();
        Self {
            bytes_freed: cleared.bytes_freed,
            kept,
        }
    }
}

/// Off the window's thread, because it reads every folder of the cache.
#[tauri::command(async)]
pub fn cache_info(folder: State<'_, CacheFolder>, queue: State<'_, Queue>) -> CacheInfo {
    folder.info(queue.cache_folder())
}

/// Returns the folder from the next start on, when that is another one. Nothing is moved or deleted.
#[tauri::command(async)]
pub fn set_cache_folder(
    folder: State<'_, CacheFolder>,
    queue: State<'_, Queue>,
    picked: PathBuf,
) -> Result<Option<PathBuf>, String> {
    let chosen = folder.choose(&picked)?;
    queue.set_cache_folder(chosen.clone());
    Ok(folder.next(chosen))
}

/// The window names no path, so it can open nothing else (D12).
#[tauri::command(async)]
pub fn open_cache_folder(folder: State<'_, CacheFolder>) -> Result<(), String> {
    let root = folder.cache().root();
    fs::create_dir_all(root).map_err(|e| cannot_use(root, &e))?;
    // Explorer splits its command line at commas, which the standard quoting leaves bare.
    let mut quoted = OsString::from("\"");
    quoted.push(root);
    quoted.push("\"");
    Command::new("explorer.exe")
        .raw_arg(quoted)
        .spawn()
        .map(drop)
        .map_err(|e| format!("cannot open {}: {e}", root.display()))
}

#[tauri::command(async)]
pub fn clear_cache(
    folder: State<'_, CacheFolder>,
    gate: State<'_, CacheGate>,
) -> Result<ClearedCache, String> {
    gate.clear(|| folder.cache().clear_parts().into())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::app_settings;

    /// An app whose default folder is `<dir>/default`.
    fn app(dir: &Path, chosen: Option<PathBuf>) -> CacheFolder {
        CacheFolder::of(&dir.join("default"), false, chosen)
    }

    #[test]
    fn the_environment_goes_before_the_choice_and_that_before_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let [from_env, chosen] = ["env", "chosen"].map(|name| dir.path().join(name));
        let used = |fixed, chosen| {
            let folder = CacheFolder::of(&from_env, fixed, chosen);
            folder.cache().root().to_owned()
        };
        assert_eq!(used(true, Some(chosen.clone())), from_env);
        assert_eq!(used(false, Some(chosen.clone())), chosen);
        assert_eq!(used(false, None), from_env);
    }

    #[test]
    fn a_cache_gets_its_own_folder_in_the_picked_one() {
        for (picked, folder) in [
            (r"D:\Music", r"D:\Music\sstem"),
            (r"D:\x\sstem", r"D:\x\sstem"),
            (r"D:\x\SSTEM\", r"D:\x\SSTEM\"),
            (r"D:\", r"D:\sstem"),
        ] {
            assert_eq!(cache_folder_in(Path::new(picked)), Path::new(folder));
        }
    }

    #[test]
    fn a_choice_is_saved_for_the_next_start_and_the_running_app_keeps_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join(app_settings::FILE);
        let (window, _states) = mpsc::channel();
        let queue = Queue::new(settings.clone(), dir.path().join("Stems"), window);
        let folder = app(dir.path(), queue.cache_folder());
        let default = dir.path().join("default");
        assert_eq!(folder.info(queue.cache_folder()).next_folder, None);

        queue.set_cache_folder(folder.choose(&dir.path().join("Music")).unwrap());

        let chosen = dir.path().join("Music").join("sstem");
        let info = folder.info(queue.cache_folder());
        assert_eq!(info.folder, default);
        assert_eq!(info.next_folder.as_ref(), Some(&chosen));
        assert_eq!(folder.cache().root(), default);
        assert_eq!(fs::read_dir(&chosen).unwrap().count(), 0);
        let (saved, notice) = app_settings::load(&settings);
        assert_eq!((saved.cache_folder.as_ref(), notice), (Some(&chosen), None));
        let restarted = app(dir.path(), saved.cache_folder);
        assert_eq!(restarted.cache().root(), chosen);
        assert_eq!(restarted.next(Some(chosen)), None);
    }

    #[test]
    fn choosing_the_folder_in_use_takes_a_change_back() {
        let dir = tempfile::tempdir().unwrap();
        let chosen = dir.path().join("Music").join("sstem");
        fs::create_dir_all(&chosen).unwrap();
        // What the user put there does not matter: it is in use already.
        fs::write(chosen.join("notes.txt"), "").unwrap();
        let folder = app(dir.path(), Some(chosen.clone()));
        for picked in ["Music", "music", "Music/sstem"] {
            let choice = folder.choose(&dir.path().join(picked)).unwrap();
            assert_eq!(choice.as_ref(), Some(&chosen), "{picked}");
            assert_eq!(folder.next(choice), None, "{picked}");
        }

        let default = dir.path().join("local").join("sstem");
        let folder = CacheFolder::of(&default, false, None);
        assert_eq!(folder.choose(&dir.path().join("local")), Ok(None));
    }

    #[test]
    fn a_folder_that_cannot_be_a_cache_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let folder = app(dir.path(), None);
        assert!(folder.choose(Path::new("Music")).is_err());

        let file = dir.path().join("file");
        fs::write(&file, "").unwrap();
        assert!(folder.choose(&file).is_err());

        let checkout = dir.path().join("sstem");
        fs::create_dir_all(checkout.join("tools")).unwrap();
        fs::create_dir(checkout.join("ort.deleting-1")).unwrap();
        assert_eq!(folder.choose(&checkout), Ok(Some(checkout.clone())));
        fs::write(checkout.join("README.md"), "").unwrap();
        let refusal = folder.choose(&checkout).unwrap_err();
        assert!(refusal.contains("README.md"), "{refusal}");

        let fixed = CacheFolder::of(&dir.path().join("env"), true, None);
        let refusal = fixed.choose(&dir.path().join("Music")).unwrap_err();
        assert!(refusal.contains("SSTEM_CACHE"), "{refusal}");
        assert!(!dir.path().join("Music").exists());
    }

    #[test]
    fn the_two_runtime_folders_are_one_shown_part() {
        let cleared = Cleared {
            bytes_freed: 5,
            kept: vec![CachePart::Ort, CachePart::Cuda, CachePart::Tools],
        };
        let shown = ClearedCache::from(cleared);
        assert_eq!(shown.kept, [ShownPart::Runtime, ShownPart::Tools]);
    }
}
