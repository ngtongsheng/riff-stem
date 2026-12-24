//! yt-dlp source against a fake yt-dlp (`tests/support/fake-yt-dlp.rs`); no network except the ignored test.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use riff_stem_runtime::{Cache, ErrorKind, SourceMeta, YtDlp};

const URL: &str = "https://example.test/watch?v=1";

/// Links the fake yt-dlp into `dir` under the name yt-dlp, with the given mode. A link, not a copy: Linux refuses to
/// run a file while any process holds it open for writing, and a test forking in parallel inherits a copy's handle.
fn fake(dir: &Path, mode: &str) -> PathBuf {
    let program = dir.join(format!("yt-dlp{}", std::env::consts::EXE_SUFFIX));
    fs::hard_link(env!("CARGO_BIN_EXE_fake-yt-dlp"), &program).unwrap();
    fs::write(program.with_extension("mode"), mode).unwrap();
    program
}

fn audio() -> Vec<u8> {
    (0..40_000u32).map(|i| (i % 251) as u8).collect()
}

fn open_with(
    mode: &str,
) -> (
    tempfile::TempDir,
    riff_stem_runtime::Result<(SourceMeta, impl Read)>,
) {
    // Next to the built fake: a hard link cannot cross filesystems.
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = fake(dir.path(), mode);
    let cache = Cache::new(dir.path().join("cache"));
    let yt_dlp = YtDlp::resolve(&cache, Some(&program), &mut |_| {}).unwrap();
    let opened = yt_dlp.open(URL, &mut |_| {});
    (dir, opened)
}

#[test]
fn reads_metadata_then_streams_every_byte() {
    let (dir, opened) = open_with("ok");
    let (meta, mut stream) = opened.unwrap();

    assert_eq!(
        meta,
        SourceMeta {
            url: URL.to_owned(),
            title: "Fake Title".to_owned(),
            duration: Some(12.5),
        }
    );
    let mut got = Vec::new();
    stream.read_to_end(&mut got).unwrap();
    assert_eq!(got, audio());

    let log = fs::read_to_string(dir.path().join("yt-dlp.args")).unwrap();
    let calls: Vec<&str> = log.lines().collect();
    assert_eq!(calls.len(), 2, "one metadata call, one stream call: {log}");
    assert!(calls[0].contains("--print"));
    assert!(
        calls[1].contains("-f bestaudio[acodec^=mp4a]/bestaudio[acodec=mp3]/bestaudio -o -"),
        "AAC or MP3 decodes without ffmpeg; anything else only as a fallback: {log}"
    );
    assert!(
        calls.iter().all(|c| c.ends_with(&format!("-- {URL}"))),
        "the URL goes after `--` so it cannot be read as an option: {log}"
    );
    assert!(
        calls.iter().all(|c| !c.contains("--js-runtimes")),
        "an override path gets no managed deno: {log}"
    );
}

#[test]
fn failures_are_source_errors_with_yt_dlps_message() {
    for (mode, message) in [
        ("unsupported", "Unsupported URL"),
        ("403", "HTTP Error 403"),
        ("stream-403", "HTTP Error 403"),
    ] {
        let (_dir, opened) = open_with(mode);
        let err = opened.err().unwrap_or_else(|| panic!("{mode} should fail"));
        assert_eq!(err.kind(), ErrorKind::Source, "{mode}");
        assert!(err.to_string().contains(message), "{mode}: {err}");
    }
}

#[test]
fn a_stream_cut_short_ends_in_a_read_error() {
    let (_dir, opened) = open_with("cut");
    let (_meta, mut stream) = opened.unwrap();

    let err = stream.read_to_end(&mut Vec::new()).unwrap_err();

    assert!(err.to_string().contains("connection reset"), "{err}");
}

#[test]
fn a_missing_program_is_a_source_error() {
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    let yt_dlp = YtDlp::resolve(
        &cache,
        Some(&dir.path().join("no-such-yt-dlp")),
        &mut |_| {},
    )
    .unwrap();

    let err = yt_dlp.open(URL, &mut |_| {}).err().unwrap();

    assert_eq!(err.kind(), ErrorKind::Source);
    assert!(err.to_string().contains("cannot run"), "{err}");
}

/// Big Buck Bunny, Blender Foundation, CC BY 3.0. Only metadata and the first audio bytes are read.
#[cfg(feature = "managed-tools")]
#[test]
#[ignore = "needs the network: downloads yt-dlp and deno, reads one YouTube video"]
fn source_managed_tools_read_a_creative_commons_video() {
    let cache_dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(cache_dir.path());
    let yt_dlp = YtDlp::resolve(&cache, None, &mut |_| {}).unwrap();

    let (meta, mut stream) = yt_dlp
        .open("https://www.youtube.com/watch?v=YE7VzlLtp-4", &mut |_| {})
        .unwrap();

    assert!(meta.title.contains("Big Buck Bunny"), "{}", meta.title);
    assert!(meta.duration.is_some_and(|d| d > 300.0));
    let mut first = vec![0; 64 * 1024];
    stream.read_exact(&mut first).unwrap();
}
