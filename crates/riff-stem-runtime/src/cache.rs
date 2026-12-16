use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// Root of everything the runtime downloads. Passed explicitly; only `from_env` reads the environment (D3).
#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
}

impl Cache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn from_env() -> Result<Self> {
        resolve_root(|name| std::env::var_os(name))
            .map(Self::new)
            .ok_or(Error::NoCacheRoot)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn models(&self) -> PathBuf {
        self.root.join("models")
    }

    pub fn ort(&self) -> PathBuf {
        self.root.join("ort")
    }

    pub fn cuda(&self) -> PathBuf {
        self.root.join("cuda")
    }

    pub fn tools(&self) -> PathBuf {
        self.root.join("tools")
    }

    pub fn locks(&self) -> PathBuf {
        self.root.join("locks")
    }
}

fn resolve_root(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let get = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(root) = get("RIFF_STEM_CACHE") {
        return Some(root);
    }
    if cfg!(windows) {
        get("LOCALAPPDATA").map(|p| p.join("riff-stem"))
    } else if cfg!(target_os = "macos") {
        get("HOME").map(|p| p.join("Library/Caches/riff-stem"))
    } else {
        get("XDG_CACHE_HOME")
            .or_else(|| get("HOME").map(|p| p.join(".cache")))
            .map(|p| p.join("riff-stem"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| OsString::from(v))
        }
    }

    #[test]
    fn override_wins_over_platform_default() {
        let env = env_of(&[("RIFF_STEM_CACHE", "/x/cache"), ("HOME", "/h")]);
        assert_eq!(resolve_root(env), Some(PathBuf::from("/x/cache")));
    }

    #[test]
    fn empty_override_is_ignored() {
        let env = env_of(&[("RIFF_STEM_CACHE", ""), ("HOME", "/h")]);
        assert_ne!(resolve_root(env), Some(PathBuf::from("")));
    }

    #[test]
    fn nothing_set_means_no_root() {
        assert_eq!(resolve_root(env_of(&[])), None);
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn linux_prefers_xdg_then_home() {
        let both = env_of(&[("XDG_CACHE_HOME", "/xdg"), ("HOME", "/h")]);
        assert_eq!(resolve_root(both), Some(PathBuf::from("/xdg/riff-stem")));
        let home = env_of(&[("HOME", "/h")]);
        assert_eq!(
            resolve_root(home),
            Some(PathBuf::from("/h/.cache/riff-stem"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_uses_local_app_data() {
        let env = env_of(&[("LOCALAPPDATA", "C:\\L")]);
        assert_eq!(
            resolve_root(env),
            Some(PathBuf::from("C:\\L").join("riff-stem"))
        );
    }

    #[test]
    fn subdirs_hang_off_the_root() {
        let cache = Cache::new("/r");
        assert_eq!(cache.models(), Path::new("/r").join("models"));
        assert_eq!(cache.locks(), Path::new("/r").join("locks"));
    }
}
