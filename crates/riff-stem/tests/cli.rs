//! The built binary through its process interface: the agent contract on stdout and the exit codes. Every run
//! gets its own temp `RIFF_STEM_CACHE` (P30) and a `RIFF_STEM_CONFIG` inside it, never the user's.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use riff_stem_runtime::Registry;
use serde_json::Value;
use tempfile::TempDir;

/// Re-record after a deliberate contract change (and bump `SCHEMA_VERSION`):
/// `cargo run -q -p riff-stem -- describe > crates/riff-stem/tests/fixtures/contract.schema.json`, then pretty-print
/// it for readable diffs (the test compares parsed JSON).
const FIXTURE: &str = include_str!("fixtures/contract.schema.json");

fn command(cache: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_riff-stem"));
    command
        .args(args)
        .env("RIFF_STEM_CACHE", cache)
        .env("RIFF_STEM_CONFIG", cache.join("config"));
    command
}

fn riff_stem(cache: &Path, args: &[&str]) -> Output {
    command(cache, args).output().expect("the binary runs")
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

/// Runs with every stream piped or null, as an agent does: nothing can prompt. Returns the error's message.
fn unprompted_input_failure(args: &[&str]) -> String {
    let cache = TempDir::new().unwrap();
    let output = command(cache.path(), args)
        .stdin(Stdio::null())
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2), "{args:?}");
    let report = report(&output);
    assert_eq!(report["status"], "failed");
    assert_eq!(report["error"]["code"], 2);
    assert_eq!(report["error"]["kind"], "input");
    report["error"]["message"].as_str().unwrap().to_owned()
}

#[test]
fn a_bare_run_without_a_terminal_names_separate() {
    for args in [&[][..], &["--json"]] {
        let message = unprompted_input_failure(args);
        assert!(
            message.contains("riff-stem separate <INPUTS>..."),
            "{message}"
        );
    }
}

#[test]
fn separate_without_inputs_is_a_json_input_failure() {
    for args in [&["separate"][..], &["--json", "separate"]] {
        unprompted_input_failure(args);
    }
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
    assert_eq!(models.len(), 58);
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
    assert_eq!(models.len(), 58 + registry.unsupported().len());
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
fn a_flag_of_another_method_is_a_json_input_failure_before_any_download() {
    let dir = TempDir::new().unwrap();
    let song = dir.path().join("song.wav");
    write_wav(&song);
    let song = song.to_str().unwrap();
    for (model, flags, method) in [
        ("UVR-DeNoise-Lite", &["--overlap", "0.5"][..], "MDX-Net"),
        ("UVR-DeNoise-Lite", &["--denoise"], "MDX-Net"),
        (UVR_ID, &["--window", "512"], "VR"),
        (UVR_ID, &["--aggression", "-5"], "VR"),
    ] {
        let args = ["--json", "separate", song, "--model", model];
        let out = ["--out", dir.path().to_str().unwrap()];
        let output = riff_stem(dir.path(), &[&args[..], flags, &out].concat());
        assert_eq!(output.status.code(), Some(2), "{flags:?}");
        let error = report(&output)["results"][0]["error"].clone();
        assert_eq!(error["kind"], "input");
        assert!(error["message"].as_str().unwrap().contains(method));
        assert!(!dir.path().join("models").exists());
    }
}

#[test]
fn a_window_or_aggression_out_of_range_is_a_json_input_failure() {
    let cache = TempDir::new().unwrap();
    for (flag, reason) in [
        ("--window=256", "320, 512 or 1024"),
        ("--aggression=101", "-100 and 100"),
    ] {
        let output = riff_stem(cache.path(), &["--json", "separate", "song.wav", flag]);
        assert_eq!(output.status.code(), Some(2), "{flag}");
        let error = report(&output)["error"].clone();
        assert_eq!(error["kind"], "input");
        assert!(
            error["message"].as_str().unwrap().contains(reason),
            "{error}"
        );
    }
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

/// A `separate` of a missing input, which needs no model: the run fails after the settings are handled.
fn separate_missing(dir: &Path, flags: &[&str]) -> Output {
    let args = [&["--json", "separate", "missing.wav"][..], flags].concat();
    command(dir, &args)
        .current_dir(dir)
        .output()
        .expect("the binary runs")
}

fn saved_settings(dir: &Path) -> Value {
    let text = fs::read_to_string(dir.join("config/settings.json")).expect("settings were saved");
    serde_json::from_str(&text).unwrap()
}

/// The message of a run that stopped before its inputs.
fn settings_error(output: &Output, code: i32, kind: &str) -> String {
    assert_eq!(output.status.code(), Some(code));
    let report = report(output);
    assert_eq!(report["command"], "error");
    assert_eq!(report["error"]["kind"], kind);
    report["error"]["message"].as_str().unwrap().to_owned()
}

#[test]
fn saved_settings_apply_to_a_later_run() {
    let dir = TempDir::new().unwrap();
    let flags = [
        "--model",
        UVR_ID,
        "--format",
        "flac",
        "--out",
        "stems",
        "--save-as",
        "kara",
    ];
    let output = separate_missing(dir.path(), &flags);
    // The input fails, and the settings are saved all the same.
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(report(&output)["command"], "separate");
    let kara = saved_settings(dir.path())["presets"]["kara"].clone();
    assert_eq!(kara["model"], UVR_ID);
    assert_eq!(kara["format"], "flac");
    let out = Path::new(kara["out"].as_str().unwrap());
    assert!(out.is_absolute() && out.ends_with("stems"), "{out:?}");
    assert_eq!(
        fs::canonicalize(out.parent().unwrap()).unwrap(),
        fs::canonicalize(dir.path()).unwrap()
    );

    let flags = ["--settings", "kara", "--device", "cpu", "--save-as", "copy"];
    let output = separate_missing(dir.path(), &flags);
    assert_eq!(report(&output)["command"], "separate");
    let mut expected = kara;
    expected["device"] = "cpu".into();
    assert_eq!(saved_settings(dir.path())["presets"]["copy"], expected);
}

#[test]
fn an_unknown_settings_name_lists_the_saved_ones() {
    let dir = TempDir::new().unwrap();
    separate_missing(dir.path(), &["--save-as", "kara"]);
    let output = separate_missing(dir.path(), &["--settings", "nope"]);
    let message = settings_error(&output, 2, "input");
    assert!(
        message.contains("nope") && message.contains("kara"),
        "{message}"
    );
}

#[test]
fn save_as_of_an_unusable_setting_writes_nothing() {
    let dir = TempDir::new().unwrap();
    let long = "n".repeat(65);
    let cases: [&[&str]; 6] = [
        &["--model", "nope", "--save-as", "x"],
        &["--model", UVR_ID, "--overlap", "2", "--save-as", "x"],
        &["--overlap", "0.5", "--save-as", "x"],
        &["--denoise", "--save-as", "x"],
        &["--model", UVR_ID, "--stems", "drums", "--save-as", "x"],
        &["--save-as", &long],
    ];
    for flags in cases {
        settings_error(&separate_missing(dir.path(), flags), 2, "input");
        assert!(!dir.path().join("config").exists(), "{flags:?}");
    }
}

#[test]
fn a_malformed_settings_file_is_an_input_failure() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("config")).unwrap();
    fs::write(dir.path().join("config/settings.json"), "{").unwrap();
    let output = separate_missing(dir.path(), &["--settings", "kara"]);
    let message = settings_error(&output, 2, "input");
    assert!(message.contains("settings.json"), "{message}");
}

#[test]
fn a_failed_settings_write_is_an_output_failure() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("config"), "not a directory").unwrap();
    let output = separate_missing(dir.path(), &["--save-as", "kara"]);
    settings_error(&output, 8, "output");
}

#[test]
fn separate_help_states_the_settings_flags_and_the_defaults() {
    let dir = TempDir::new().unwrap();
    let output = riff_stem(dir.path(), &["separate", "--help"]);
    let help = String::from_utf8(output.stdout).unwrap();
    for text in [
        "--settings <NAME>",
        "--save-as <NAME>",
        "Default: best",
        "Default: wav",
        "Default: auto",
    ] {
        assert!(help.contains(text), "{text} missing:\n{help}");
    }
}
