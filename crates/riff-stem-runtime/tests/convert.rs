//! Pulling a VR model against a fake uv (`tests/support/fake-uv.rs`) and the in-process HTTP server; no network, no
//! Python.
#![cfg(feature = "managed-tools")]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use riff_stem_runtime::{Cache, ErrorKind, Event, Precision, Registry, Result, models};
use tempfile::TempDir;

mod common;
use common::{Server, payload, serve, sha256_hex};

const ID: &str = "test-vr";

struct Setup {
    dir: TempDir,
    cache: Cache,
    registry: Registry,
    server: Server,
    events: Vec<Event>,
}

impl Setup {
    fn new() -> Self {
        let body = payload();
        let server = serve(body.clone(), true);
        let registry = Registry::parse(&format!(
            r#"
[[model]]
id = "{ID}"
arch = "vr"
stems = ["vocals", "instrumental"]
licence = "unknown"
source = "https://example.invalid/card"
status = "params-checked"
chunk = {{ layout = "1band_sr44100_hl1024", arch_size = 31191, nout = 16, nout_lstm = 128 }}

[model.files.fp32]
file = "test.pth"
url = "{url}"
size = {size}
sha256 = "{sha}"
vram_per_chunk_mib = 100
"#,
            url = server.url,
            size = body.len(),
            sha = sha256_hex(&body),
        ))
        .unwrap();
        // Next to the built fake uv: a hard link cannot cross filesystems.
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let setup = Self {
            cache: Cache::new(dir.path()),
            dir,
            registry,
            server,
            events: Vec::new(),
        };
        // A present directory counts as installed, so the runtime takes this for its pinned uv.
        fs::create_dir_all(setup.uv("")).unwrap();
        let exe = format!("uv{}", std::env::consts::EXE_SUFFIX);
        // A link, not a copy: Linux refuses to run a file that a test forking in parallel still holds open.
        fs::hard_link(env!("CARGO_BIN_EXE_fake-uv"), setup.uv(&exe)).unwrap();
        setup
    }

    fn uv(&self, file: &str) -> PathBuf {
        self.dir.path().join("tools/uv-0.14.0").join(file)
    }

    fn model(&self, file: &str) -> PathBuf {
        self.dir.path().join("models").join(ID).join(file)
    }

    fn pull(&mut self) -> Result<PathBuf> {
        let events = &mut self.events;
        models::pull(&self.cache, &self.registry, ID, Precision::Fp32, &mut |e| {
            events.push(e);
        })
    }

    fn is_downloaded(&self) -> bool {
        let listed = models::list(&self.cache, &self.registry)[0].files[0].downloaded;
        let path = models::path(&self.cache, &self.registry, ID, Precision::Fp32);
        assert_eq!(listed, path.is_some());
        listed
    }

    fn downloads(&self) -> usize {
        self.server.requests.lock().unwrap().len()
    }

    fn conversions(&self) -> usize {
        fs::read_to_string(self.uv("uv.args")).map_or(0, |log| log.lines().count())
    }
}

#[test]
fn a_pull_converts_once_and_keeps_only_the_onnx_file() {
    let mut setup = Setup::new();
    assert!(!setup.is_downloaded());

    let path = setup.pull().unwrap();
    assert_eq!(path, setup.model("test.onnx"));
    assert_eq!(fs::read(&path).unwrap(), b"converted model");
    assert!(!setup.model("test.pth").exists());
    assert!(setup.is_downloaded());
    let files = fs::read_dir(setup.model("")).unwrap().count();
    assert_eq!(files, 2, "the ONNX file and its stamp");

    let converts: Vec<_> = setup
        .events
        .iter()
        .filter_map(|e| match e {
            Event::Convert { what, done } => Some((what.as_str(), *done)),
            _ => None,
        })
        .collect();
    assert_eq!(converts, [("test-vr fp32", false), ("test-vr fp32", true)]);

    let args = fs::read_to_string(setup.uv("uv.args")).unwrap();
    assert!(args.contains("--locked"), "{args}");
    assert!(
        args.trim_end()
            .ends_with("--bins 1024 --arch-size 31191 --nout 16 --nout-lstm 128"),
        "{args}"
    );

    assert_eq!(setup.pull().unwrap(), path);
    assert_eq!((setup.downloads(), setup.conversions()), (1, 1));

    models::rm(&setup.cache, &setup.registry, ID).unwrap();
    assert!(!setup.is_downloaded());
}

#[test]
fn a_failed_conversion_keeps_the_checkpoint_and_no_onnx_file() {
    let mut setup = Setup::new();
    fs::write(setup.uv("uv.mode"), "fail").unwrap();

    let error = setup.pull().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Download);
    let message = error.to_string();
    assert!(
        message.contains("unexpected key in state_dict"),
        "{message}"
    );
    assert!(!setup.is_downloaded());
    let files: Vec<_> = fs::read_dir(setup.model(""))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(files, ["test.pth"]);

    // The next pull converts the kept checkpoint.
    fs::write(setup.uv("uv.mode"), "").unwrap();
    setup.pull().unwrap();
    assert!(setup.is_downloaded());
    assert_eq!(setup.downloads(), 1);
}

#[test]
fn another_converter_revision_converts_again() {
    let mut setup = Setup::new();
    setup.pull().unwrap();
    let stamp = setup.model("test.onnx.toml");
    let text = fs::read_to_string(&stamp).unwrap();
    let old: String = text
        .lines()
        .map(|line| match line.starts_with("converter") {
            true => "converter = \"old\"\n".to_owned(),
            false => format!("{line}\n"),
        })
        .collect();
    assert_ne!(old, text);
    fs::write(&stamp, old).unwrap();

    assert!(!setup.is_downloaded());
    setup.pull().unwrap();
    assert!(setup.is_downloaded());
    assert_eq!(setup.conversions(), 2);
}

#[test]
fn an_onnx_file_of_another_size_is_not_downloaded() {
    let mut setup = Setup::new();
    let path = setup.pull().unwrap();
    fs::write(&path, b"cut").unwrap();

    assert!(!setup.is_downloaded());
    setup.pull().unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"converted model");
}

#[test]
fn the_converters_output_never_reaches_stdout_or_stderr() {
    // Runs the first test again in a process whose streams can be read; a child would inherit them.
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_pull_converts_once_and_keeps_only_the_onnx_file",
            "--nocapture",
        ])
        .output()
        .unwrap();
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8_lossy(&text);
    assert!(text.contains("1 passed"), "{text}");
    assert!(!text.contains("CONVERTER NOISE"), "{text}");
}
