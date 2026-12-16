//! `doctor`: the runtime's probe plus the cache on disk and the URL tools present (D12).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use riff_stem_runtime::{Cache, Probe, probe};

use crate::contract::{
    CacheUsage, DoctorReport, GpuDevice, GpuInfo, PendingDownload, Status, ToolsInfo,
};

pub fn run(cache: &Cache) -> riff_stem_runtime::Result<DoctorReport> {
    let Probe {
        gpu,
        auto,
        downloads,
    } = probe(cache)?;
    let (gpu, gpu_error) = match gpu {
        Ok(nvidia) => (
            Some(GpuInfo {
                cuda_version: nvidia.cuda_version.to_string(),
                driver: nvidia.driver,
                gpus: nvidia
                    .gpus
                    .into_iter()
                    .map(|g| GpuDevice {
                        name: g.name,
                        memory_total_mib: g.memory_total_mib,
                        memory_free_mib: g.memory_free_mib,
                    })
                    .collect(),
            }),
            None,
        ),
        Err(reason) => (None, Some(reason)),
    };
    Ok(DoctorReport {
        status: Status::Ok,
        gpu,
        gpu_error,
        auto: auto.name().to_ascii_lowercase(),
        downloads: downloads
            .into_iter()
            .map(|(what, bytes)| PendingDownload { what, bytes })
            .collect(),
        cache: CacheUsage {
            root: cache.root().to_string_lossy().into_owned(),
            bytes: bytes_under(cache.root()),
        },
        tools: tools(cache),
        error: None,
    })
}

/// Size of the files under `dir`; links are not followed and unreadable entries count as nothing.
fn bytes_under(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(io::Result::ok)
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => bytes_under(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// What a URL input would run, without downloading anything: the managed copy first, then PATH.
fn tools(cache: &Cache) -> ToolsInfo {
    let exe = |name: &str| format!("{name}{}", env::consts::EXE_SUFFIX);
    let (yt_dlp, deno) = (exe("yt-dlp"), exe("deno"));
    let managed = cfg!(feature = "managed-tools");
    let managed_yt_dlp =
        Some(cache.tools().join("yt-dlp").join(&yt_dlp)).filter(|path| managed && path.is_file());
    let managed_deno = managed.then(|| find_managed_deno(cache, &deno)).flatten();
    let shown = |path: PathBuf| path.to_string_lossy().into_owned();
    ToolsInfo {
        yt_dlp: managed_yt_dlp.or_else(|| on_path(&yt_dlp)).map(shown),
        deno: managed_deno.or_else(|| on_path(&deno)).map(shown),
    }
}

fn find_managed_deno(cache: &Cache, file: &str) -> Option<PathBuf> {
    fs::read_dir(cache.tools())
        .ok()?
        .filter_map(io::Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("deno-"))
        .map(|entry| entry.path().join(file))
        .find(|path| path.is_file())
}

fn on_path(file: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(file))
        .find(|path| path.is_file())
}

pub fn human(report: &DoctorReport) -> String {
    let mut lines = Vec::new();
    match (&report.gpu, &report.gpu_error) {
        (Some(nvidia), _) => {
            for gpu in &nvidia.gpus {
                lines.push(format!(
                    "gpu: {}, {} of {} MiB free (driver {}, CUDA {})",
                    gpu.name,
                    gpu.memory_free_mib,
                    gpu.memory_total_mib,
                    nvidia.driver,
                    nvidia.cuda_version
                ));
            }
        }
        (None, reason) => lines.push(format!(
            "gpu: none ({})",
            reason.as_deref().unwrap_or("unknown reason")
        )),
    }
    lines.push(format!("auto: {}", report.auto));
    if report.downloads.is_empty() {
        lines.push("downloads: none needed".to_owned());
    }
    for download in &report.downloads {
        lines.push(format!(
            "download: {} ({} MB)",
            download.what,
            download.bytes >> 20
        ));
    }
    lines.push(format!(
        "cache: {} ({} MB)",
        report.cache.root,
        report.cache.bytes >> 20
    ));
    for (name, path) in [
        ("yt-dlp", &report.tools.yt_dlp),
        ("deno", &report.tools.deno),
    ] {
        lines.push(format!(
            "{name}: {}",
            path.as_deref().unwrap_or("not found")
        ));
    }
    lines.join("\n")
}
