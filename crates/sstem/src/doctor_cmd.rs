//! `doctor`: the runtime's probe plus the cache on disk and the URL tools present (D12).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use comfy_table::ColumnConstraint;
use sstem_runtime::{Cache, Ffmpeg, Probe, find_ffmpeg, on_path, probe};

use crate::contract::{
    CacheUsage, DoctorReport, GpuDevice, GpuInfo, PendingDownload, Status, ToolsInfo,
};
use crate::table;

pub fn run(cache: &Cache) -> sstem_runtime::Result<DoctorReport> {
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
    let mut downloads: Vec<PendingDownload> = downloads
        .into_iter()
        .map(|(what, bytes)| PendingDownload { what, bytes })
        .collect();
    let ffmpeg = match find_ffmpeg(cache) {
        Ffmpeg::OnPath(path) | Ffmpeg::Cached(path) => Some(path),
        // Pending only here: with an ffmpeg at hand none is ever downloaded.
        Ffmpeg::Download(bytes) => {
            downloads.push(PendingDownload {
                what: "ffmpeg".to_owned(),
                bytes,
            });
            None
        }
        Ffmpeg::Unavailable => None,
    };
    Ok(DoctorReport {
        status: Status::Ok,
        gpu,
        gpu_error,
        auto: auto.name().to_ascii_lowercase(),
        downloads,
        cache: CacheUsage {
            root: cache.root().to_string_lossy().into_owned(),
            bytes: bytes_under(cache.root()),
        },
        tools: tools(cache, ffmpeg),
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

/// What would run, without downloading anything. For URL inputs the managed copy first, then PATH; ffmpeg the other
/// way round, as the runtime resolves it.
fn tools(cache: &Cache, ffmpeg: Option<PathBuf>) -> ToolsInfo {
    let exe = |name: &str| format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let managed = cfg!(feature = "managed-tools");
    let managed_yt_dlp = Some(cache.tools().join("yt-dlp").join(exe("yt-dlp")))
        .filter(|path| managed && path.is_file());
    let managed_deno = managed
        .then(|| find_managed_deno(cache, &exe("deno")))
        .flatten();
    let shown = |path: PathBuf| path.to_string_lossy().into_owned();
    ToolsInfo {
        yt_dlp: managed_yt_dlp.or_else(|| on_path("yt-dlp")).map(shown),
        deno: managed_deno.or_else(|| on_path("deno")).map(shown),
        ffmpeg: ffmpeg.map(shown),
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

/// The longest row name, `auto device`, so the lines after the table align with it.
const NAME_WIDTH: usize = 11;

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

    let mut table = table::new(width);
    for (name, value) in &rows {
        table.add_row([*name, value]);
    }
    if let Some(names) = table.column_mut(0) {
        names.set_constraint(ColumnConstraint::ContentWidth);
    }

    // Outside the table, which would break a long path: a broken path cannot be copied.
    let shown = |path: &Option<String>| path.clone().unwrap_or_else(|| "not found".to_owned());
    let lines = [
        ("cache", report.cache.root.clone()),
        ("cache size", table::size(report.cache.bytes)),
        ("yt-dlp", shown(&report.tools.yt_dlp)),
        ("deno", shown(&report.tools.deno)),
        ("ffmpeg", shown(&report.tools.ffmpeg)),
    ]
    .map(|(name, value)| format!("{name:<NAME_WIDTH$}  {value}"));
    format!("{}\n{}", table::render(table), lines.join("\n"))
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
            gpu_error: Some(format!("nvidia-smi was not found{}", " on PATH".repeat(12))),
            auto: "cpu".to_owned(),
            downloads: Vec::new(),
            cache: CacheUsage {
                root: root.clone(),
                bytes: 3 << 29,
            },
            tools: ToolsInfo {
                yt_dlp: None,
                deno: None,
                ffmpeg: None,
            },
            error: None,
        };
        let text = render(&report, Some(80));

        assert!(text.contains("none: nvidia-smi was not found"), "{text}");
        assert!(text.contains("nothing needs downloading"), "{text}");
        assert!(text.contains("1.5 GB"), "{text}");
        assert!(text.contains(&root), "{text}");
        // Only the path may be wider than the terminal.
        assert!(
            text.lines()
                .all(|line| line.contains(&root) || line.chars().count() <= 80),
            "{text}"
        );
    }
}
