//! The built binary on the eval clip with the real model on CUDA, then the cached rerun (D15). Ignored: it needs the
//! RTX desktop and the assets in `$RIFF_STEM_SCRATCH` (default `<repo>/scratch`): `eval/mix.wav`, the fp16 model in
//! `cache/models` or `models`, and ideally `cache/{ort,cuda}` (without them the run downloads about 1.4 GB). Run:
//!
//! ```sh
//! bash scripts/gpu.sh --restore
//! bash scripts/gpu.sh cargo test -p riff-stem --release --test real_model -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use riff_stem_runtime::{Precision, Registry};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
#[ignore = "needs the RTX desktop and scratch assets"]
fn separates_the_eval_clip_on_cuda_then_reruns_cached() {
    let scratch = std::env::var_os("RIFF_STEM_SCRATCH").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scratch"),
        PathBuf::from,
    );
    let mix = scratch.join("eval/mix.wav");
    if !mix.is_file() {
        println!("skipped: missing {}", mix.display());
        return;
    }
    let registry = Registry::embedded().unwrap();
    let model = registry.by_preset("best").unwrap();
    let file = &model.files[&Precision::Fp16];
    let candidates = [
        scratch
            .join("cache/models")
            .join(&model.id)
            .join(&file.file),
        scratch.join("models").join(&file.file),
    ];
    let Some(weights) = candidates
        .iter()
        .find(|path| sha256(path).is_some_and(|hash| hash == file.sha256))
    else {
        println!("skipped: no file with the registry's sha256 in {candidates:?}");
        return;
    };

    let temp = tempfile::tempdir().unwrap();
    let cache = temp.path().join("cache");
    link(
        weights,
        &cache.join("models").join(&model.id).join(&file.file),
    );
    for libraries in ["ort", "cuda"] {
        link_tree(
            &scratch.join("cache").join(libraries),
            &cache.join(libraries),
        );
    }
    let out = temp.path().join("out");

    let (first, events, elapsed) = separate(&cache, &mix, &out);
    let result = &first["results"][0];
    assert_eq!(first["status"], "ok", "{first}");
    assert_eq!(result["cached"], false, "{first}");
    assert_eq!(result["device"], "cuda", "{first}\n{events}");
    assert_eq!(result["precision"], "fp16", "{first}");
    assert!(!events.contains(r#""event":"fallback""#), "{events}");
    let stems = result["stems"].as_array().unwrap();
    assert_eq!(stems.len(), 2, "{first}");
    for stem in stems {
        assert!(
            Path::new(stem["path"].as_str().unwrap()).is_file(),
            "{stem}"
        );
    }
    println!(
        "separated on {} ({}) in {:.2} s wall",
        result["device"],
        result["precision"],
        elapsed.as_secs_f64()
    );

    let (second, events, elapsed) = separate(&cache, &mix, &out);
    assert_eq!(second["status"], "ok", "{second}");
    assert_eq!(second["results"][0]["cached"], true, "{second}\n{events}");
    assert_eq!(second["results"][0]["stems"], result["stems"]);
    println!("cached rerun in {:.2} s wall", elapsed.as_secs_f64());
}

fn separate(cache: &Path, mix: &Path, out: &Path) -> (Value, String, Duration) {
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_riff-stem"))
        .env("RIFF_STEM_CACHE", cache)
        .args(["--json", "separate"])
        .arg(mix)
        .arg("--out")
        .arg(out)
        .output()
        .unwrap();
    let elapsed = started.elapsed();
    let events = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "{}\n{}\n{events}",
        output.status,
        String::from_utf8_lossy(&output.stdout)
    );
    let report = serde_json::from_slice(&output.stdout).unwrap();
    (report, events, elapsed)
}

fn sha256(path: &Path) -> Option<String> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut fs::File::open(path).ok()?, &mut hasher).ok()?;
    Some(
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    )
}

fn link(from: &Path, to: &Path) {
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    if fs::hard_link(from, to).is_err() {
        fs::copy(from, to).unwrap();
    }
}

fn link_tree(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    for entry in entries {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            link_tree(&entry.path(), &target);
        } else {
            link(&entry.path(), &target);
        }
    }
}
