//! The built binary through its process interface: the agent contract on stdout and the exit codes. Every run
//! gets its own temp `RIFF_STEM_CACHE` (P30).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

/// Re-record after a deliberate contract change (and bump `SCHEMA_VERSION`):
/// `cargo run -q -p riff-stem -- describe > crates/riff-stem/tests/fixtures/contract.schema.json`, then pretty-print
/// it for readable diffs (the test compares parsed JSON).
const FIXTURE: &str = include_str!("fixtures/contract.schema.json");

fn riff_stem(cache: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_riff-stem"))
        .args(args)
        .env("RIFF_STEM_CACHE", cache)
        .output()
        .expect("the binary runs")
}

/// Stdout must be exactly one JSON object.
fn report(output: &Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf-8 stdout");
    let value: Value = serde_json::from_str(&stdout).expect("stdout is one JSON value");
    assert!(value.is_object(), "{stdout}");
    assert_eq!(value["schema_version"], "1.0.0");
    value
}

#[test]
fn describe_matches_the_committed_schema() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(cache.path(), &["describe"]);
    assert_eq!(output.status.code(), Some(0));
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    assert_eq!(
        report(&output),
        fixture,
        "the contract changed: re-record the fixture and bump SCHEMA_VERSION"
    );
}

#[test]
fn separate_without_inputs_is_a_json_input_failure() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(cache.path(), &["--json", "separate"]);
    assert_eq!(output.status.code(), Some(2));
    let report = report(&output);
    assert_eq!(report["status"], "failed");
    assert_eq!(report["error"]["code"], 2);
    assert_eq!(report["error"]["kind"], "input");
}

#[test]
fn unknown_device_is_a_json_input_failure() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(
        cache.path(),
        &["--json", "separate", "song.wav", "--device", "directml"],
    );
    assert_eq!(output.status.code(), Some(2));
    let report = report(&output);
    assert_eq!(report["status"], "failed");
    assert_eq!(report["error"]["kind"], "input");
}

#[test]
fn cache_dir_prints_the_root() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(cache.path(), &["cache", "dir", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let report = report(&output);
    assert_eq!(report["command"], "cache");
    assert_eq!(Path::new(report["root"].as_str().unwrap()), cache.path());
}

#[test]
fn cache_clear_empties_the_root_and_counts_bytes() {
    let cache = TempDir::new().unwrap();
    fs::create_dir_all(cache.path().join("models/x")).unwrap();
    fs::write(cache.path().join("models/x/a.onnx"), [0u8; 100]).unwrap();
    fs::write(cache.path().join("b.bin"), [0u8; 23]).unwrap();
    let output = riff_stem(cache.path(), &["cache", "clear", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let report = report(&output);
    assert_eq!(report["status"], "ok");
    assert_eq!(report["bytes_freed"], 123);
    assert!(cache.path().is_dir());
    assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
}

#[test]
fn cache_clear_of_a_missing_root_frees_nothing() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(&cache.path().join("absent"), &["cache", "clear", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(report(&output)["bytes_freed"], 0);
}
