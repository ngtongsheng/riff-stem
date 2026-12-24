//! ffmpeg, for the formats sstem cannot handle itself (P8): the one on PATH first, else with `managed-tools` a
//! pinned LGPL build in the cache's `tools/`.

use std::env;
use std::ffi::OsStr;
use std::path::PathBuf;

#[cfg(feature = "managed-tools")]
use crate::tools::FfmpegPin;
use crate::{Cache, Event, Result};

/// Where ffmpeg would come from now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ffmpeg {
    OnPath(PathBuf),
    /// Fetched earlier.
    Cached(PathBuf),
    /// Neither; [`ffmpeg`] would download this many bytes.
    Download(u64),
    /// Neither, and this build or platform does not fetch it.
    Unavailable,
}

/// Finds out without downloading anything.
pub fn find_ffmpeg(cache: &Cache) -> Ffmpeg {
    let path = env::var_os("PATH");
    #[cfg(feature = "managed-tools")]
    return FfmpegPin::embedded().find(cache, path.as_deref());
    #[cfg(not(feature = "managed-tools"))]
    {
        let _ = cache;
        search(path.as_deref(), &exe_name("ffmpeg")).map_or(Ffmpeg::Unavailable, Ffmpeg::OnPath)
    }
}

/// The ffmpeg to run, fetched first when there is none. `None` when there is none and none can be fetched.
pub fn ffmpeg(cache: &Cache, events: &mut dyn FnMut(Event)) -> Result<Option<PathBuf>> {
    let path = env::var_os("PATH");
    #[cfg(feature = "managed-tools")]
    return FfmpegPin::embedded().resolve(cache, path.as_deref(), events);
    #[cfg(not(feature = "managed-tools"))]
    {
        let _ = (cache, events);
        Ok(search(path.as_deref(), &exe_name("ffmpeg")))
    }
}

/// The executable `name` on PATH.
pub fn on_path(name: &str) -> Option<PathBuf> {
    search(env::var_os("PATH").as_deref(), &exe_name(name))
}

pub(crate) fn exe_name(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

pub(crate) fn search(path: Option<&OsStr>, file: &str) -> Option<PathBuf> {
    env::split_paths(path?)
        .map(|dir| dir.join(file))
        .find(|candidate| candidate.is_file())
}
