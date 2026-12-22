//! The built binary through its process interface: the agent contract on stdout and the exit codes. Every run
//! gets its own temp `RIFF_STEM_CACHE` (P30).

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use riff_stem_runtime::Registry;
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

const UVR_ID: &str = "UVR_MDXNET_KARA_2";

fn write_wav(path: &Path) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for _ in 0..1_400 {
        writer.write_sample(0_i16).unwrap();
    }
    writer.finalize().unwrap();
}

/// Stdout must be exactly one JSON object.
fn report(output: &Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf-8 stdout");
    let value: Value = serde_json::from_str(&stdout).expect("stdout is one JSON value");
    assert!(value.is_object(), "{stdout}");
    assert_eq!(value["schema_version"], riff_stem::contract::SCHEMA_VERSION);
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

fn listed_model(cache: &Path, id: &str) -> Value {
    let output = riff_stem(cache, &["models", "list", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let report = report(&output);
    let models = report["models"].as_array().unwrap();
    models.iter().find(|m| m["id"] == id).unwrap().clone()
}

#[test]
fn models_list_and_rm_follow_the_cache() {
    let id = "mel-roformer-vocals";
    let cache = TempDir::new().unwrap();
    let files = listed_model(cache.path(), id)["files"].clone();
    assert!(
        files
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["downloaded"] == false)
    );

    let registry = Registry::embedded().unwrap();
    let file = registry
        .get(id)
        .unwrap()
        .files
        .values()
        .min_by_key(|f| f.size)
        .unwrap();
    let dir = cache.path().join("models").join(id);
    fs::create_dir_all(&dir).unwrap();
    // Presence is a size check, so an empty file of the registry's size stands in for the weights.
    fs::File::create(dir.join(&file.file))
        .unwrap()
        .set_len(file.size)
        .unwrap();
    let model = listed_model(cache.path(), id);
    let listed = model["files"].as_array().unwrap();
    let listed = listed
        .iter()
        .find(|f| f["file"] == file.file.as_str())
        .unwrap();
    assert_eq!(listed["downloaded"], true);

    let output = riff_stem(cache.path(), &["models", "rm", id, "--json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(report(&output)["removed"], 1);
    assert!(!dir.exists());

    let output = riff_stem(cache.path(), &["models", "rm", "best", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(report(&output)["removed"], 0);
}

fn list(cache: &Path, extra: &[&str]) -> Vec<Value> {
    let output = riff_stem(cache, &[&["models", "list", "--json"], extra].concat());
    assert_eq!(output.status.code(), Some(0));
    report(&output)["models"].as_array().unwrap().clone()
}

#[test]
fn models_list_shows_the_runnable_models() {
    let cache = TempDir::new().unwrap();
    let models = list(cache.path(), &[]);
    assert_eq!(models.len(), 32);
    assert!(models.iter().all(|m| m["supported"] == true));
    let uvr = models.iter().find(|m| m["id"] == UVR_ID).unwrap();
    assert_eq!(uvr["preset"], "");
    assert_ne!(uvr["name"], "");
}

#[test]
fn models_list_all_adds_the_unsupported_models() {
    let cache = TempDir::new().unwrap();
    let registry = Registry::embedded().unwrap();
    let models = list(cache.path(), &["--all"]);
    assert_eq!(models.len(), 32 + registry.unsupported().len());
    let unsupported: Vec<_> = models.iter().filter(|m| m["supported"] == false).collect();
    assert_eq!(unsupported.len(), registry.unsupported().len());
    assert!(unsupported.iter().all(|m| m["preset"] == ""));
}

#[test]
fn an_unsupported_model_is_a_json_input_failure() {
    let dir = TempDir::new().unwrap();
    let registry = Registry::embedded().unwrap();
    let id = registry.unsupported()[0].id.as_str();
    let song = dir.path().join("song.wav");
    write_wav(&song);
    let args = ["--json", "separate", song.to_str().unwrap(), "--model", id];
    let out = ["--out", dir.path().to_str().unwrap()];
    let output = riff_stem(dir.path(), &[&args[..], &out[..]].concat());
    assert_eq!(output.status.code(), Some(2));
    let error = report(&output)["results"][0]["error"].clone();
    assert_eq!(error["kind"], "input");
    assert!(error["message"].as_str().unwrap().contains("not supported"));

    let output = riff_stem(dir.path(), &["models", "pull", id, "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let message = report(&output)["error"]["message"].clone();
    assert!(message.as_str().unwrap().contains("not supported"));
}

#[test]
fn separate_takes_a_model_or_a_preset_not_both() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(
        cache.path(),
        &[
            "--json", "separate", "song.wav", "--model", UVR_ID, "--preset", "best",
        ],
    );
    assert_eq!(output.status.code(), Some(2));
    let report = report(&output);
    assert_eq!(report["command"], "error");
    assert_eq!(report["error"]["kind"], "input");
}

#[test]
fn models_pull_of_an_unknown_model_is_a_json_input_failure() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(cache.path(), &["models", "pull", "nope", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let report = report(&output);
    assert_eq!(report["status"], "failed");
    assert_eq!(report["error"]["kind"], "input");
}

#[test]
fn doctor_reports_auto_gpu_and_downloads() {
    let cache = TempDir::new().unwrap();
    let output = riff_stem(cache.path(), &["doctor", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let report = report(&output);
    let fields = report.as_object().unwrap();
    assert!(fields.contains_key("gpu"));
    assert!(report["gpu"].is_object() || report["gpu_error"].is_string());
    assert!(report["auto"].is_string());
    assert!(report["downloads"].is_array());
}
