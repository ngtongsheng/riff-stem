//! Managed ONNX Runtime library: Microsoft's v1.31.0 release archives, pinned here (D4 revised, D5).
//!
//! The CUDA set's library also carries the CPU provider, so falling back to the CPU stays in-process.

use std::fs;
use std::path::PathBuf;

use crate::archive::{self, Format};
use crate::{Cache, Error, Event, Result, cuda, download};

/// ONNX Runtime version all sets share; ort `2.0.0-rc.15` targets API 31.
pub const VERSION: &str = "1.31.0";

/// Which ONNX Runtime build to load. One process loads one (D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrtSet {
    /// CPU, plus CoreML on macOS.
    Base,
    /// CUDA 13 and CPU. Windows and Linux x64 only.
    Cuda,
}

impl OrtSet {
    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Cuda => "cuda",
        }
    }
}

struct OrtArchive {
    url: &'static str,
    sha256: &'static str,
    size: u64,
    /// The library `riff_stem_engine::init` loads.
    dylib: &'static str,
    /// Provider libraries ONNX Runtime loads from the dylib's directory.
    providers: &'static [&'static str],
}

impl OrtArchive {
    fn what(&self) -> &'static str {
        archive::file_name(self.url)
    }

    /// Only the libraries under the archive's `lib/` directory (not the debug-symbol bundles with the same names).
    fn keeps(&self, path: &str) -> bool {
        let mut parts = path.rsplit('/');
        let name = parts.next().unwrap_or_default();
        parts.next() == Some("lib") && (name == self.dylib || self.providers.contains(&name))
    }
}

macro_rules! release_url {
    ($file:literal) => {
        concat!(
            "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/",
            $file
        )
    };
}

#[cfg(all(windows, target_arch = "x86_64"))]
static BASE: Option<OrtArchive> = Some(OrtArchive {
    url: release_url!("onnxruntime-win-x64-1.31.0.zip"),
    sha256: "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
    size: 82_887_349,
    dylib: "onnxruntime.dll",
    providers: &["onnxruntime_providers_shared.dll"],
});
#[cfg(all(windows, target_arch = "x86_64"))]
static CUDA: Option<OrtArchive> = Some(OrtArchive {
    url: release_url!("onnxruntime-win-x64-gpu_cuda13-1.31.0.zip"),
    sha256: "d332ccf84acb769a11364cddd4e8d2992a168d16be472d5ba70b279b644552f5",
    size: 309_484_217,
    dylib: "onnxruntime.dll",
    providers: &[
        "onnxruntime_providers_shared.dll",
        "onnxruntime_providers_cuda.dll",
    ],
});

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
static BASE: Option<OrtArchive> = Some(OrtArchive {
    url: release_url!("onnxruntime-linux-x64-1.31.0.tgz"),
    sha256: "cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57",
    size: 11_408_003,
    dylib: "libonnxruntime.so.1.31.0",
    providers: &["libonnxruntime_providers_shared.so"],
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
static CUDA: Option<OrtArchive> = Some(OrtArchive {
    url: release_url!("onnxruntime-linux-x64-gpu_cuda13-1.31.0.tgz"),
    sha256: "2867dec99c6a4926e8142361b9d4d1518c16c85b854b4d41d28d65d3b2c81135",
    size: 244_574_938,
    dylib: "libonnxruntime.so.1.31.0",
    providers: &[
        "libonnxruntime_providers_shared.so",
        "libonnxruntime_providers_cuda.so",
    ],
});

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
static BASE: Option<OrtArchive> = Some(OrtArchive {
    url: release_url!("onnxruntime-osx-arm64-1.31.0.tgz"),
    sha256: "1031b36dd3bdaa8d976a6130d9cf2a05e9be320b93ae804f8427b91dc3432afc",
    size: 36_549_009,
    dylib: "libonnxruntime.1.31.0.dylib",
    providers: &[],
});

#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", target_arch = "aarch64")
)))]
static BASE: Option<OrtArchive> = None;
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
static CUDA: Option<OrtArchive> = None;

fn archive_of(set: OrtSet) -> Result<&'static OrtArchive> {
    let archive = match set {
        OrtSet::Base => BASE.as_ref(),
        OrtSet::Cuda => CUDA.as_ref(),
    };
    archive.ok_or(Error::Unsupported {
        what: format!("ONNX Runtime {} set", set.name()),
    })
}

/// Returns the ONNX Runtime library of `set`, downloading, verifying and unpacking it into the cache first.
pub fn ensure(cache: &Cache, set: OrtSet, events: &mut dyn FnMut(Event)) -> Result<PathBuf> {
    let archive = archive_of(set)?;
    let dir = dir(cache, set);
    if !dir.is_dir() {
        let what = archive.what();
        let downloaded = download(
            archive.url,
            &cache.ort().join("downloads").join(what),
            archive.sha256,
            archive.size,
            what,
            events,
        )?;
        archive::install(&dir, |temp| {
            let wanted = 1 + archive.providers.len();
            let got = archive::extract(
                &downloaded,
                Format::of(archive.url),
                temp,
                &|p| archive.keeps(p),
                what,
            )?;
            if got == wanted {
                Ok(())
            } else {
                Err(Error::Extract {
                    what: what.to_owned(),
                    reason: format!("found {got} of the {wanted} expected libraries"),
                })
            }
        })?;
        // The unpacked set is what counts; the archive would only double the disk use.
        let _ = fs::remove_file(&downloaded);
    }
    Ok(dir.join(archive.dylib))
}

/// Where `ensure` unpacks `set`; it counts as installed when this directory exists.
pub fn dir(cache: &Cache, set: OrtSet) -> PathBuf {
    cache.ort().join(format!("{VERSION}-{}", set.name()))
}

/// The part of [`plan`] not yet in the cache.
pub fn missing(cache: &Cache, set: OrtSet) -> Vec<(&'static str, u64)> {
    let mut items = Vec::new();
    if !dir(cache, set).is_dir()
        && let Ok(archive) = archive_of(set)
    {
        items.push((archive.what(), archive.size));
    }
    if set == OrtSet::Cuda {
        items.extend(cuda::missing(cache));
    }
    items
}

/// Everything `ensure` for `set` (plus `cuda::ensure` for the CUDA set) downloads, as `(what, bytes)`, so the
/// size can be shown before fetching (P10). Empty when the platform has no such set.
pub fn plan(set: OrtSet) -> Vec<(&'static str, u64)> {
    let mut items: Vec<_> = archive_of(set)
        .map(|a| vec![(a.what(), a.size)])
        .unwrap_or_default();
    if set == OrtSet::Cuda {
        items.extend(cuda::plan());
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_are_well_formed() {
        for archive in [&BASE, &CUDA].into_iter().flatten() {
            assert!(
                archive
                    .url
                    .starts_with("https://github.com/microsoft/onnxruntime/releases/"),
                "{}",
                archive.url
            );
            assert!(archive.url.contains(VERSION));
            assert_eq!(archive.sha256.len(), 64);
            assert!(archive.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
            assert!(archive.size > 1_000_000);
        }
    }

    #[test]
    fn keeps_lib_files_only() {
        let archive = OrtArchive {
            url: "",
            sha256: "",
            size: 0,
            dylib: "libonnxruntime.1.31.0.dylib",
            providers: &["libonnxruntime_providers_shared.so"],
        };
        assert!(archive.keeps("./onnxruntime-osx-arm64-1.31.0/lib/libonnxruntime.1.31.0.dylib"));
        assert!(archive.keeps("pkg/lib/libonnxruntime_providers_shared.so"));
        assert!(!archive.keeps(
            "pkg/lib/libonnxruntime.1.31.0.dylib.dSYM/Contents/Resources/DWARF/libonnxruntime.1.31.0.dylib"
        ));
        assert!(!archive.keeps("pkg/lib/libonnxruntime.dylib"));
    }

    #[test]
    fn cuda_plan_adds_the_cuda_libraries() {
        let base = plan(OrtSet::Base);
        let cuda = plan(OrtSet::Cuda);
        if CUDA.is_some() {
            assert!(cuda.len() > base.len());
            let total: u64 = cuda.iter().map(|(_, bytes)| bytes).sum();
            assert!(total > 1_000_000_000, "CUDA set is over 1 GB, got {total}");
        } else {
            assert!(cuda.is_empty());
        }
    }

    #[test]
    fn unsupported_set_is_an_input_error() {
        if CUDA.is_none() {
            let err = ensure(&Cache::new("unused"), OrtSet::Cuda, &mut |_| {}).unwrap_err();
            assert_eq!(err.kind(), crate::ErrorKind::Input);
        }
    }
}
