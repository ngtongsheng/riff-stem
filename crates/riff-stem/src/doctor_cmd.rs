//! `doctor`: the runtime's probe plus the cache on disk and the URL tools present (D12).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use comfy_table::ColumnConstraint;
use riff_stem_runtime::{Cache, Probe, probe};

use crate::contract::{
    CacheUsage, DoctorReport, GpuDevice, GpuInfo, PendingDownload, Status, ToolsInfo,
};
use crate::table;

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

/// Terminal text.
pub fn human(report: &DoctorReport) -> String {
    render(report, None)
}

fn render(report: &DoctorReport, width: Option<u16>) -> String {
    let mut rows: Vec<(&str, String)> = Vec::new();
    match (&report.gpu, &report.gpu_error) {
        (Some(nvidia), _) => {
            for gpu in &nvidia.gpus {
                rows.push((
                    "GPU",
                    format!(
                        "{}, {} free of {} (driver {}, CUDA {})",
                        gpu.name,
                        table::size(gpu.memory_free_mib << 20),
                        table::size(gpu.memory_total_mib << 20),
                        nvidia.driver,
                        nvidia.cuda_version
                    ),
                ));
            }
        }
        (None, reason) => rows.push((
            "GPU",
            format!("none: {}", reason.as_deref().unwrap_or("unknown reason")),
        )),
    }
    rows.push(("auto device", report.auto.clone()));
    if report.downloads.is_empty() {
        rows.push(("downloads", "nothing needs downloading".to_owned()));
    }
    for download in &report.downloads {
        rows.push((
            "download",
            format!("{} ({})", download.what, table::size(download.bytes)),
        ));
    }
    let mut paths = vec![report.cache.root.as_str()];
    rows.push(("cache", report.cache.root.clone()));
    rows.push(("cache size", table::size(report.cache.bytes)));
    for (name, path) in [
        ("yt-dlp", &report.tools.yt_dlp),
        ("deno", &report.tools.deno),
    ] {
        paths.extend(path.as_deref());
        rows.push((name, path.clone().unwrap_or_else(|| "not found".to_owned())));
    }

    let mut table = table::new(width);
    for (name, value) in &rows {
        table.add_row([*name, value]);
    }
    if let Some(names) = table.column_mut(0) {
        names.set_constraint(ColumnConstraint::ContentWidth);
    }
    // Wide enough for the longest path, so that no path is broken and each can be copied.
    let longest = paths.iter().map(|path| path.chars().count()).max();
    table::at_least(&mut table, 1, longest.unwrap_or(0));
    table::render(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_says_why_there_is_no_gpu_and_keeps_paths_whole() {
        let root = format!("C:\\{}\\cache", "long-folder-name\\".repeat(5));
        let report = DoctorReport {
            status: Status::Ok,
            gpu: None,
            gpu_error: Some("nvidia-smi was not found".to_owned()),
            auto: "cpu".to_owned(),
            downloads: Vec::new(),
            cache: CacheUsage {
                root: root.clone(),
                bytes: 3 << 29,
            },
            tools: ToolsInfo {
                yt_dlp: None,
                deno: None,
            },
            error: None,
        };
        let text = render(&report, Some(80));

        assert!(text.contains("none: nvidia-smi was not found"), "{text}");
        assert!(text.contains("nothing needs downloading"), "{text}");
        assert!(text.contains("1.5 GB"), "{text}");
        assert!(text.contains(&root), "{text}");
    }
}
