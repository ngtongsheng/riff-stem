//! uv, which runs the model converter (P12, D5): the pinned release with `managed-tools`, else the one on PATH.
//! Python, packages and caches stay in the cache's `tools/`, and nothing of the user's Python or uv setup leaks in.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(feature = "managed-tools")]
use crate::tools::{self, PinnedBuild};
use crate::{Cache, Error, Event, Result, hidden_command};

#[cfg(feature = "managed-tools")]
const VERSION: &str = "0.14.0";

#[cfg(feature = "managed-tools")]
mod builds {
    use super::PinnedBuild;

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(super) static UV: Option<PinnedBuild> = Some(PinnedBuild {
        archive: "uv-x86_64-pc-windows-msvc.zip",
        sha256: "4599e5fcab7f4eb1c1524c2ead0a95f825971b5d32015cdc22477193b4b7e27f",
        size: 15_809_813,
        exe: "uv.exe",
    });
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub(super) static UV: Option<PinnedBuild> = Some(PinnedBuild {
        archive: "uv-x86_64-unknown-linux-gnu.tar.gz",
        sha256: "5ef099434875a9c9178db4c6d058b829f9b0619aaf9258ee38dec848acc216b9",
        size: 17_300_110,
        exe: "uv",
    });
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    pub(super) static UV: Option<PinnedBuild> = Some(PinnedBuild {
        archive: "uv-aarch64-apple-darwin.tar.gz",
        sha256: "9f29a3f22aff771cb5695eb5e3f77e359177e6d09ea0278b0aa3928ec6b63fb1",
        size: 14_761_448,
        exe: "uv",
    });
    #[cfg(not(any(
        all(windows, target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "macos", target_arch = "aarch64")
    )))]
    pub(super) static UV: Option<PinnedBuild> = None;
}

/// Returns the pinned uv, downloading, verifying and unpacking it first.
#[cfg(feature = "managed-tools")]
pub(crate) fn uv(cache: &Cache, events: &mut dyn FnMut(Event)) -> Result<PathBuf> {
    let build = builds::UV.as_ref().ok_or(Error::Unsupported {
        what: "managed uv".to_owned(),
    })?;
    let release = format!("https://github.com/astral-sh/uv/releases/download/{VERSION}/");
    tools::pinned(cache, &format!("uv-{VERSION}"), &release, build, events)
}

#[cfg(not(feature = "managed-tools"))]
pub(crate) fn uv(_cache: &Cache, _events: &mut dyn FnMut(Event)) -> Result<PathBuf> {
    Ok(PathBuf::from("uv"))
}

/// A `uv run` of `script` with exactly its lock file's packages. The caller adds the script's arguments.
pub(crate) fn script(uv: &Path, cache: &Cache, script: &Path) -> Result<Command> {
    let home = cache.tools().join("uv");
    let temp = home.join("tmp");
    fs::create_dir_all(&temp).map_err(|e| Error::io(&temp, e))?;

    let mut command = hidden_command(uv);
    for (name, _) in std::env::vars_os() {
        if is_python_or_uv_setting(&name) {
            command.env_remove(name);
        }
    }
    command
        .env("UV_CACHE_DIR", home.join("cache"))
        .env("UV_PYTHON_INSTALL_DIR", home.join("python"))
        .env("UV_PYTHON_CACHE_DIR", home.join("python-downloads"))
        .env("UV_CREDENTIALS_DIR", home.join("credentials"))
        .env("UV_PYTHON_PREFERENCE", "only-managed")
        .env("UV_PYTHON_INSTALL_BIN", "0")
        .env("UV_PYTHON_INSTALL_REGISTRY", "0")
        .env("UV_NO_CONFIG", "1")
        .env("UV_NO_PROGRESS", "1")
        // uv keeps its lock files in the temp directory.
        .env("TMPDIR", &temp)
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .stdin(Stdio::null())
        // The explicit version keeps a `.python-version` file near the working directory out of it.
        .args(["run", "--locked", "--python", "3.12", "--script"])
        .arg(script);
    Ok(command)
}

fn is_python_or_uv_setting(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    name.starts_with("UV_")
        || name.starts_with("PYTHON")
        || ["VIRTUAL_ENV", "CONDA_PREFIX"].contains(&name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_and_uv_settings_are_dropped_and_the_rest_kept() {
        for dropped in [
            "PYTHONPATH",
            "PYTHONHOME",
            "VIRTUAL_ENV",
            "UV_INDEX_URL",
            "uv_offline",
        ] {
            assert!(is_python_or_uv_setting(dropped.as_ref()), "{dropped}");
        }
        for kept in ["PATH", "HTTPS_PROXY", "SSL_CERT_FILE", "SYSTEMROOT"] {
            assert!(!is_python_or_uv_setting(kept.as_ref()), "{kept}");
        }
    }
}
