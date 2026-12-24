//! Converts UVR's VR checkpoints to ONNX with the embedded Python converter (P12, D1, D6).
//!
//! A checkpoint is a pickle, so it is only loaded after its sha256 matched the registry, and with
//! `weights_only=True`. The ONNX file counts as valid together with a stamp that names what it was made from.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::vr_layout::VrChunk;
use crate::{Cache, Error, Event, Result, archive, uv};

/// The converter as the binary carries it: path inside its directory, content.
const CONVERTER: [(&str, &str); 7] = [
    ("NOTICES", include_str!("../converter/NOTICES")),
    ("convert.py", include_str!("../converter/convert.py")),
    (
        "convert.py.lock",
        include_str!("../converter/convert.py.lock"),
    ),
    (
        "vr_network/layers.py",
        include_str!("../converter/vr_network/layers.py"),
    ),
    (
        "vr_network/layers_new.py",
        include_str!("../converter/vr_network/layers_new.py"),
    ),
    (
        "vr_network/nets.py",
        include_str!("../converter/vr_network/nets.py"),
    ),
    (
        "vr_network/nets_new.py",
        include_str!("../converter/vr_network/nets_new.py"),
    ),
];

/// How many of the converter's last output lines an error quotes.
const ERROR_LINES: usize = 5;

/// Changes with any converter file, so an edited converter never reuses an old conversion.
static REVISION: LazyLock<String> = LazyLock::new(|| {
    let mut hasher = Sha256::new();
    for (path, content) in CONVERTER {
        hasher.update(path);
        hasher.update([0]);
        hasher.update(content);
        hasher.update([0]);
    }
    hasher.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
});

/// Lies next to the ONNX file and says what it was made from.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    source_sha256: String,
    converter: String,
    onnx_size: u64,
}

/// Where the ONNX file of a checkpoint goes.
pub(crate) fn onnx_path(checkpoint: &Path) -> PathBuf {
    checkpoint.with_extension("onnx")
}

fn stamp_path(onnx: &Path) -> PathBuf {
    onnx.with_extension("onnx.toml")
}

/// Whether `onnx` is this converter's complete output for the checkpoint with `source_sha256`.
pub(crate) fn is_current(onnx: &Path, source_sha256: &str) -> bool {
    let Ok(meta) = fs::metadata(onnx) else {
        return false;
    };
    let stamp = fs::read_to_string(stamp_path(onnx))
        .ok()
        .and_then(|text| toml::from_str::<Stamp>(&text).ok());
    stamp.is_some_and(|stamp| {
        stamp
            == Stamp {
                source_sha256: source_sha256.to_owned(),
                converter: REVISION.clone(),
                onnx_size: meta.len(),
            }
    })
}

/// Converts a checkpoint whose sha256 the caller has verified, then deletes it. A failure keeps the checkpoint, so
/// a retry does not download it again, and leaves no ONNX file.
pub(crate) fn to_onnx(
    cache: &Cache,
    checkpoint: &Path,
    source_sha256: &str,
    chunk: &VrChunk,
    what: &str,
    events: &mut dyn FnMut(Event),
) -> Result<PathBuf> {
    let onnx = onnx_path(checkpoint);
    // An old conversion must be gone before the new stamp is written, or a crash in between would validate it.
    for stale in [&onnx, &stamp_path(&onnx)] {
        remove_if_present(stale)?;
    }
    let uv = uv::uv(cache, events)?;
    let script = install_converter(cache)?;

    let report = |done| Event::Convert {
        what: what.to_owned(),
        done,
    };
    events(report(false));
    let temp = onnx.with_extension(format!("onnx.tmp-{}", std::process::id()));
    let converted = run(cache, &uv, &script, checkpoint, &temp, chunk, what)
        .and_then(|()| publish(&temp, &onnx, source_sha256));
    if let Err(error) = converted {
        // The conversion's own error matters more than a leftover, which `models rm` clears.
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    // The ONNX file is valid without this; a checkpoint that cannot be deleted only costs disk space.
    let _ = fs::remove_file(checkpoint);
    events(report(true));
    Ok(onnx)
}

fn publish(temp: &Path, onnx: &Path, source_sha256: &str) -> Result<()> {
    let stamp = Stamp {
        source_sha256: source_sha256.to_owned(),
        converter: REVISION.clone(),
        onnx_size: fs::metadata(temp).map_err(|e| Error::io(temp, e))?.len(),
    };
    let text = toml::to_string(&stamp).map_err(|e| Error::Manifest(e.to_string()))?;
    let stamp = stamp_path(onnx);
    fs::write(&stamp, text).map_err(|e| Error::io(&stamp, e))?;
    fs::rename(temp, onnx).map_err(|e| Error::io(onnx, e))
}

fn run(
    cache: &Cache,
    uv: &Path,
    script: &Path,
    checkpoint: &Path,
    target: &Path,
    chunk: &VrChunk,
    what: &str,
) -> Result<()> {
    let failed = |reason: String| Error::Convert {
        what: what.to_owned(),
        reason,
    };
    let mut command = uv::script(uv, cache, script)?;
    command
        .arg("--source")
        .arg(checkpoint)
        .arg("--target")
        .arg(target);
    let sizes = [
        ("--bins", Some(chunk.layout.bins)),
        ("--arch-size", Some(chunk.arch_size)),
        ("--nout", chunk.nout),
        ("--nout-lstm", chunk.nout_lstm),
    ];
    for (flag, size) in sizes {
        if let Some(size) = size {
            command.args([flag, &size.to_string()]);
        }
    }
    // `output` captures both streams: stdout and stderr belong to the JSON contract.
    let output = command
        .output()
        .map_err(|e| failed(format!("cannot run {}: {e}", uv.display())))?;
    if !output.status.success() {
        return Err(failed(format!(
            "{}: {}",
            output.status,
            last_lines(&output)
        )));
    }
    if !target.is_file() {
        return Err(failed("the converter wrote no file".to_owned()));
    }
    Ok(())
}

fn last_lines(output: &Output) -> String {
    let stream = if output.stderr.trim_ascii().is_empty() {
        &output.stdout
    } else {
        &output.stderr
    };
    let text = String::from_utf8_lossy(stream);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines[lines.len().saturating_sub(ERROR_LINES)..].join(" | ")
}

/// Writes the embedded converter to `tools/` once per revision and returns the script's path.
fn install_converter(cache: &Cache) -> Result<PathBuf> {
    let dir = cache.tools().join(format!("vr-converter-{}", *REVISION));
    if !dir.is_dir() {
        archive::install(&dir, |temp| {
            for (path, content) in CONVERTER {
                let path = temp.join(path);
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
                }
                fs::write(&path, content).map_err(|e| Error::io(&path, e))?;
            }
            Ok(())
        })?;
    }
    Ok(dir.join("convert.py"))
}

fn remove_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(path, e)),
        _ => Ok(()),
    }
}
