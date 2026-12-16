//! Model cache behaviour against a test manifest and the in-process HTTP server; no network.

use std::fs;

use riff_stem_runtime::{Cache, ErrorKind, Precision, Registry, Status, models};

mod common;
use common::{payload, serve, sha256_hex};

fn manifest(url: &str, body: &[u8]) -> String {
    format!(
        r#"
[[model]]
id = "test-model"
preset = "test"
arch = "mel-band-roformer"
stems = ["vocals", "instrumental"]
licence = "MIT"
source = "https://example.invalid/card"
status = "params-checked"

[model.chunk]
n_fft = 2048
hop = 441
dim_t = 1101
num_overlap = 1

[model.files.fp32]
file = "test.fp32.onnx"
url = "{url}"
size = {size}
sha256 = "{sha}"
vram_per_chunk_mib = 100

[model.files.fp16]
file = "test.fp16.onnx"
url = "http://127.0.0.1:1/unused"
size = 10
sha256 = "{zeros}"
vram_per_chunk_mib = 50
"#,
        size = body.len(),
        sha = sha256_hex(body),
        zeros = "0".repeat(64),
    )
}

#[test]
fn list_tracks_which_precisions_are_downloaded() {
    let body = payload();
    let server = serve(body.clone(), true);
    let registry = Registry::parse(&manifest(&server.url, &body)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());

    let before = models::list(&cache, &registry);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].id, "test-model");
    assert_eq!(before[0].status, Status::ParamsChecked);
    assert!(before[0].files.iter().all(|f| !f.downloaded));

    models::pull(
        &cache,
        &registry,
        "test-model",
        Precision::Fp32,
        &mut |_| {},
    )
    .unwrap();

    let after = models::list(&cache, &registry);
    let downloaded: Vec<_> = after[0]
        .files
        .iter()
        .map(|f| (f.precision, f.downloaded))
        .collect();
    assert_eq!(
        downloaded,
        vec![(Precision::Fp32, true), (Precision::Fp16, false)]
    );
}

#[test]
fn pull_stores_the_file_under_the_model_and_path_finds_it() {
    let body = payload();
    let server = serve(body.clone(), true);
    let registry = Registry::parse(&manifest(&server.url, &body)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());

    assert_eq!(
        models::path(&cache, &registry, "test-model", Precision::Fp32),
        None
    );
    let pulled = models::pull(
        &cache,
        &registry,
        "test-model",
        Precision::Fp32,
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(pulled, dir.path().join("models/test-model/test.fp32.onnx"));
    assert_eq!(fs::read(&pulled).unwrap(), body);
    assert_eq!(
        models::path(&cache, &registry, "test-model", Precision::Fp32),
        Some(pulled)
    );
    assert_eq!(
        models::path(&cache, &registry, "test-model", Precision::Fp16),
        None
    );
}

#[test]
fn pulling_twice_does_not_hit_the_network_again() {
    let body = payload();
    let server = serve(body.clone(), true);
    let registry = Registry::parse(&manifest(&server.url, &body)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());

    for _ in 0..2 {
        models::pull(
            &cache,
            &registry,
            "test-model",
            Precision::Fp32,
            &mut |_| {},
        )
        .unwrap();
    }
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[test]
fn rm_deletes_the_model_files_and_is_idempotent() {
    let body = payload();
    let server = serve(body.clone(), true);
    let registry = Registry::parse(&manifest(&server.url, &body)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    models::pull(
        &cache,
        &registry,
        "test-model",
        Precision::Fp32,
        &mut |_| {},
    )
    .unwrap();

    models::rm(&cache, &registry, "test-model").unwrap();
    assert_eq!(
        models::path(&cache, &registry, "test-model", Precision::Fp32),
        None
    );
    assert!(!dir.path().join("models/test-model").exists());
    models::rm(&cache, &registry, "test-model").unwrap();
}

#[test]
fn unknown_model_is_an_input_error() {
    let body = payload();
    let registry = Registry::parse(&manifest("http://127.0.0.1:1/x", &body)).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());

    let pull = models::pull(&cache, &registry, "nope", Precision::Fp32, &mut |_| {}).unwrap_err();
    assert_eq!(pull.kind(), ErrorKind::Input);
    let rm = models::rm(&cache, &registry, "nope").unwrap_err();
    assert_eq!(rm.kind(), ErrorKind::Input);
    assert_eq!(
        models::path(&cache, &registry, "nope", Precision::Fp32),
        None
    );
}

#[test]
fn a_failed_pull_leaves_the_model_not_downloaded() {
    let body = payload();
    let server = serve(body.clone(), true);
    // Registry claims a different hash than the server body: verification must reject it.
    let wrong = manifest(&server.url, &body).replace(&sha256_hex(&body), &"1".repeat(64));
    let registry = Registry::parse(&wrong).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());

    let err = models::pull(
        &cache,
        &registry,
        "test-model",
        Precision::Fp32,
        &mut |_| {},
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Download);
    assert_eq!(
        models::path(&cache, &registry, "test-model", Precision::Fp32),
        None
    );
}
