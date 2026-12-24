//! Managed yt-dlp, deno and ffmpeg (P8, P19, D11). Compiled only with the `managed-tools` feature (P27).
//!
//! yt-dlp changes weekly, so it is verified by signature: the release's `SHA2-256SUMS` must carry a valid
//! detached signature from the embedded yt-dlp key, and the binary must match the hash listed there. deno has no
//! signature, so its hash is pinned in the table below, and so is ffmpeg's.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};

use crate::archive::{self, Format};
use crate::ffmpeg::{exe_name, search};
use crate::{Cache, Error, Event, Ffmpeg, Result, download};

const YT_DLP_RELEASE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";
const YT_DLP_KEY: &str = include_str!("../keys/yt-dlp.asc");
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const SMALL_FETCH_TIMEOUT: Duration = Duration::from_secs(60);
/// `SHA2-256SUMS` is about 1 KiB; anything near this size is not a checksum file.
const SMALL_FETCH_LIMIT: u64 = 1 << 20;

/// Where a yt-dlp release is fetched from and the key its checksum file must be signed with.
pub(crate) struct Release {
    base: String,
    key: SignedPublicKey,
}

impl Release {
    /// yt-dlp's latest GitHub release, verified with the key embedded at build time.
    pub(crate) fn latest() -> Result<Self> {
        let (key, _) = SignedPublicKey::from_string(YT_DLP_KEY)
            .map_err(|e| Error::Manifest(format!("embedded yt-dlp key: {e}")))?;
        Ok(Self {
            base: YT_DLP_RELEASE.to_owned(),
            key,
        })
    }
}

struct YtDlpBuild {
    /// Asset name in the release.
    asset: &'static str,
    /// File name in the cache.
    local: &'static str,
}

#[cfg(all(windows, target_arch = "x86_64"))]
static YT_DLP: Option<YtDlpBuild> = Some(YtDlpBuild {
    asset: "yt-dlp.exe",
    local: "yt-dlp.exe",
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
static YT_DLP: Option<YtDlpBuild> = Some(YtDlpBuild {
    asset: "yt-dlp_linux",
    local: "yt-dlp",
});
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
static YT_DLP: Option<YtDlpBuild> = Some(YtDlpBuild {
    asset: "yt-dlp_macos",
    local: "yt-dlp",
});
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", target_arch = "aarch64")
)))]
static YT_DLP: Option<YtDlpBuild> = None;

/// Returns the managed yt-dlp binary. With `refresh` off a cached copy is used as is; with it on the release's
/// checksum file is fetched and verified, and the binary is replaced when it differs.
pub(crate) fn yt_dlp(
    cache: &Cache,
    release: &Release,
    refresh: bool,
    events: &mut dyn FnMut(Event),
) -> Result<PathBuf> {
    let build = YT_DLP.as_ref().ok_or(Error::Unsupported {
        what: "managed yt-dlp".to_owned(),
    })?;
    let dest = cache.tools().join("yt-dlp").join(build.local);
    if !refresh && dest.is_file() {
        return Ok(dest);
    }

    let sums = fetch(
        &format!("{}SHA2-256SUMS", release.base),
        "yt-dlp SHA2-256SUMS",
    )?;
    let signature = fetch(
        &format!("{}SHA2-256SUMS.sig", release.base),
        "yt-dlp SHA2-256SUMS.sig",
    )?;
    verify_signature(&release.key, &sums, &signature)?;
    let sha256 = listed_hash(&sums, build.asset).ok_or_else(|| {
        failed(
            build.asset,
            "not listed in the signed SHA2-256SUMS".to_owned(),
        )
    })?;

    let url = format!("{}{}", release.base, build.asset);
    let size = content_length(&url, build.asset)?;
    download(&url, &dest, &sha256, size, build.asset, events)?;
    make_executable(&dest)?;
    Ok(dest)
}

fn verify_signature(key: &SignedPublicKey, sums: &[u8], signature: &[u8]) -> Result<()> {
    let signature = DetachedSignature::from_bytes(signature)
        .map_err(|e| failed("SHA2-256SUMS.sig", format!("unreadable signature: {e}")))?;
    signature.verify(key, sums).map_err(|e| {
        failed(
            "SHA2-256SUMS",
            format!("signature does not match the yt-dlp key: {e}"),
        )
    })
}

/// The hex hash `sums` lists for `asset`; lines look like `<hash>  <name>`.
fn listed_hash(sums: &[u8], asset: &str) -> Option<String> {
    String::from_utf8_lossy(sums).lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == asset).then(|| hash.to_ascii_lowercase())
    })
}

/// Pinned deno release: a zip holding a single executable.
const DENO_VERSION: &str = "2.9.9";

/// One platform's archive of a tool pinned by hash.
#[derive(Clone, Copy)]
pub(crate) struct PinnedBuild {
    pub(crate) archive: &'static str,
    pub(crate) sha256: &'static str,
    pub(crate) size: u64,
    /// File name of the executable inside the archive.
    pub(crate) exe: &'static str,
}

#[cfg(all(windows, target_arch = "x86_64"))]
static DENO: Option<PinnedBuild> = Some(PinnedBuild {
    archive: "deno-x86_64-pc-windows-msvc.zip",
    sha256: "efdeb5d780faba02b4af2dddaaae6b360c188f97f0e43774df56e0240b7aeade",
    size: 44_360_302,
    exe: "deno.exe",
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
static DENO: Option<PinnedBuild> = Some(PinnedBuild {
    archive: "deno-x86_64-unknown-linux-gnu.zip",
    sha256: "96d071a7efe3104f3aab665ea4cfd7be8268a9b0e1ecdb4648b0108da91dd909",
    size: 43_134_427,
    exe: "deno",
});
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
static DENO: Option<PinnedBuild> = Some(PinnedBuild {
    archive: "deno-aarch64-apple-darwin.zip",
    sha256: "09a92f9c78ae8f6215631156dd5585f038aa81f9e20d185d6f8a7dcfe925e17f",
    size: 39_730_351,
    exe: "deno",
});
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", target_arch = "aarch64")
)))]
static DENO: Option<PinnedBuild> = None;

/// Returns the managed deno executable, downloading, verifying and unpacking the pinned release first.
pub(crate) fn deno(cache: &Cache, events: &mut dyn FnMut(Event)) -> Result<PathBuf> {
    let build = DENO.as_ref().ok_or(Error::Unsupported {
        what: "managed deno".to_owned(),
    })?;
    let release = format!("https://github.com/denoland/deno/releases/download/v{DENO_VERSION}/");
    pinned(
        cache,
        &format!("deno-{DENO_VERSION}"),
        &release,
        build,
        events,
    )
}

/// A BtbN month-end autobuild, which upstream keeps for two years; the daily ones go after two weeks.
const FFMPEG_RELEASE: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/";
const FFMPEG_VERSION: &str = "n9.1-7-gb19b76de55";

// LGPL builds. Windows takes the shared one, under half the size of the static zip; the Linux static one is one file.
#[cfg(all(windows, target_arch = "x86_64"))]
static FFMPEG: Option<PinnedBuild> = Some(PinnedBuild {
    archive: "ffmpeg-n9.1-7-gb19b76de55-win64-lgpl-shared-9.1.zip",
    sha256: "6a8af335105d39a89a4314b03d913e5e2d37a54301ba3c88e9d4a02b04fdced7",
    size: 82_792_900,
    exe: "ffmpeg.exe",
});
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
static FFMPEG: Option<PinnedBuild> = Some(PinnedBuild {
    archive: "ffmpeg-n9.1-7-gb19b76de55-linux64-lgpl-9.1.tar.xz",
    sha256: "bf268ec74d429d326b1aabcce78012d463f383ada0a2d1c438f9343a753cb1d6",
    size: 58_722_972,
    exe: "ffmpeg",
});
#[cfg(not(any(
    all(windows, target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64")
)))]
static FFMPEG: Option<PinnedBuild> = None;

/// Where the pinned ffmpeg is fetched from; `build` is `None` where nothing is fetched.
pub(crate) struct FfmpegPin {
    release: String,
    build: Option<PinnedBuild>,
}

impl FfmpegPin {
    pub(crate) fn embedded() -> Self {
        Self {
            release: FFMPEG_RELEASE.to_owned(),
            build: FFMPEG,
        }
    }

    /// PATH (`path`), then the cache, then the pinned release.
    pub(crate) fn find(&self, cache: &Cache, path: Option<&OsStr>) -> Ffmpeg {
        if let Some(program) = search(path, &exe_name("ffmpeg")) {
            return Ffmpeg::OnPath(program);
        }
        let Some(build) = self.build else {
            return Ffmpeg::Unavailable;
        };
        let cached = cache.tools().join(ffmpeg_dir()).join(build.exe);
        if cached.is_file() {
            Ffmpeg::Cached(cached)
        } else {
            Ffmpeg::Download(build.size)
        }
    }

    /// What [`FfmpegPin::find`] finds, downloading, verifying and unpacking the release when that is all there is.
    pub(crate) fn resolve(
        &self,
        cache: &Cache,
        path: Option<&OsStr>,
        events: &mut dyn FnMut(Event),
    ) -> Result<Option<PathBuf>> {
        match (self.find(cache, path), self.build) {
            (Ffmpeg::OnPath(program) | Ffmpeg::Cached(program), _) => Ok(Some(program)),
            (Ffmpeg::Download(_), Some(build)) => pinned_files(
                cache,
                &ffmpeg_dir(),
                &self.release,
                &build,
                // The program and, in a shared build, its libraries; not ffplay and ffprobe.
                &|path| {
                    let mut parts = path.rsplit('/');
                    let name = parts.next().unwrap_or_default();
                    parts.next() == Some("bin") && (name == build.exe || name.ends_with(".dll"))
                },
                events,
            )
            .map(Some),
            _ => Ok(None),
        }
    }
}

fn ffmpeg_dir() -> String {
    format!("ffmpeg-{FFMPEG_VERSION}")
}

/// Returns the executable of a pinned tool from `tools/<dir>`, installing it from `release` on first use.
pub(crate) fn pinned(
    cache: &Cache,
    dir: &str,
    release: &str,
    build: &PinnedBuild,
    events: &mut dyn FnMut(Event),
) -> Result<PathBuf> {
    let keep = |path: &str| path.rsplit('/').next() == Some(build.exe);
    pinned_files(cache, dir, release, build, &keep, events)
}

/// [`pinned`] for a tool that needs more of its archive than the executable: every file `keep` accepts.
fn pinned_files(
    cache: &Cache,
    dir: &str,
    release: &str,
    build: &PinnedBuild,
    keep: &dyn Fn(&str) -> bool,
    events: &mut dyn FnMut(Event),
) -> Result<PathBuf> {
    let dir = cache.tools().join(dir);
    if !dir.is_dir() {
        let archive = download(
            &format!("{release}{}", build.archive),
            &cache.tools().join("downloads").join(build.archive),
            build.sha256,
            build.size,
            build.archive,
            events,
        )?;
        archive::install(&dir, |temp| {
            archive::extract(
                &archive,
                Format::of(build.archive),
                temp,
                keep,
                build.archive,
            )?;
            if !temp.join(build.exe).is_file() {
                return Err(Error::Extract {
                    what: build.archive.to_owned(),
                    reason: format!("no {} inside", build.exe),
                });
            }
            make_executable(&temp.join(build.exe))
        })?;
        // The unpacked executable is what counts; the archive would only double the disk use.
        let _ = fs::remove_file(&archive);
    }
    Ok(dir.join(build.exe))
}

/// For the small metadata requests; the binaries themselves go through `download`.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(SMALL_FETCH_TIMEOUT))
        .build()
        .into()
}

fn fetch(url: &str, what: &str) -> Result<Vec<u8>> {
    let mut response = agent()
        .get(url)
        .call()
        .map_err(|e| failed(what, e.to_string()))?;
    response
        .body_mut()
        .with_config()
        .limit(SMALL_FETCH_LIMIT)
        .read_to_vec()
        .map_err(|e| failed(what, e.to_string()))
}

/// Size of `url`'s body from a HEAD request; `download` needs it up front.
fn content_length(url: &str, what: &str) -> Result<u64> {
    let response = agent()
        .head(url)
        .call()
        .map_err(|e| failed(what, e.to_string()))?;
    response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| failed(what, "server did not report a size".to_owned()))
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| Error::io(path, e))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

fn failed(what: &str, reason: String) -> Error {
    Error::Download {
        what: what.to_owned(),
        reason,
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    use pgp::composed::{KeyType, SecretKeyParamsBuilder, SignedSecretKey};
    use pgp::crypto::hash::HashAlgorithm;
    use pgp::ser::Serialize;
    use pgp::types::{KeyDetails, Password};
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::ErrorKind;

    // A real release's checksum file and detached signature (yt-dlp 2026.12.12).
    const REAL_SUMS: &[u8] = include_bytes!("../tests/fixtures/yt-dlp-SHA2-256SUMS");
    const REAL_SIGNATURE: &[u8] = include_bytes!("../tests/fixtures/yt-dlp-SHA2-256SUMS.sig");

    fn throwaway_key() -> (SignedSecretKey, SignedPublicKey) {
        let secret = SecretKeyParamsBuilder::default()
            .key_type(KeyType::Ed25519Legacy)
            .can_certify(true)
            .can_sign(true)
            .primary_user_id("Test <test@example.com>".into())
            .build()
            .unwrap()
            .generate(rand::thread_rng())
            .unwrap();
        let public = SignedPublicKey::from(secret.clone());
        (secret, public)
    }

    fn sign(secret: &SignedSecretKey, data: &[u8]) -> Vec<u8> {
        DetachedSignature::sign_binary_data(
            rand::thread_rng(),
            &secret.primary_key,
            &Password::empty(),
            HashAlgorithm::Sha256,
            data,
        )
        .unwrap()
        .to_bytes()
        .unwrap()
    }

    fn sha256_hex(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Serves fixed bodies by path (GET and HEAD); returns the base URL and the "METHOD /path" log.
    fn serve(routes: Vec<(String, Vec<u8>)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let log = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&log);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut lines = BufReader::new(&stream).lines();
                let request = lines.next().unwrap().unwrap();
                for line in lines.by_ref() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                let mut parts = request.split(' ');
                let (method, path) = (parts.next().unwrap(), parts.next().unwrap());
                seen.lock().unwrap().push(format!("{method} {path}"));
                let body = routes
                    .iter()
                    .find(|(route, _)| format!("/{route}") == path)
                    .map(|(_, body)| body);
                let mut stream = &stream;
                match body {
                    Some(body) => {
                        write!(
                            stream,
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .unwrap();
                        if method == "GET" {
                            stream.write_all(body).unwrap();
                        }
                    }
                    None => write!(
                        stream,
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .unwrap(),
                }
            }
        });
        (base, log)
    }

    fn requests(log: &Arc<Mutex<Vec<String>>>, method: &str, path: &str) -> usize {
        let wanted = format!("{method} /{path}");
        log.lock().unwrap().iter().filter(|r| **r == wanted).count()
    }

    #[test]
    fn the_embedded_key_verifies_a_real_release() {
        let release = Release::latest().unwrap();
        assert_eq!(
            release.key.fingerprint().to_string().to_ascii_uppercase(),
            "AC0CBBE6848D6A873464AF4E57CF65933B5A7581"
        );

        assert!(verify_signature(&release.key, REAL_SUMS, REAL_SIGNATURE).is_ok());
        let tampered = [REAL_SUMS, b"extra\n"].concat();
        assert!(verify_signature(&release.key, &tampered, REAL_SIGNATURE).is_err());
    }

    #[test]
    fn a_signature_from_another_key_is_rejected() {
        let (secret, public) = throwaway_key();
        let (other_secret, _) = throwaway_key();
        let sums = b"abc  yt-dlp\n";

        assert!(verify_signature(&public, sums, &sign(&secret, sums)).is_ok());
        let err = verify_signature(&public, sums, &sign(&other_secret, sums)).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::Download);
        assert!(verify_signature(&public, sums, b"not a signature").is_err());
    }

    #[test]
    fn finds_the_hash_listed_for_an_asset() {
        let sums = b"AAA111  yt-dlp\nbbb222  yt-dlp.exe\nccc333 *yt-dlp_linux\n";
        assert_eq!(listed_hash(sums, "yt-dlp.exe").as_deref(), Some("bbb222"));
        assert_eq!(listed_hash(sums, "yt-dlp").as_deref(), Some("aaa111"));
        assert_eq!(listed_hash(sums, "yt-dlp_linux").as_deref(), Some("ccc333"));
        assert_eq!(listed_hash(sums, "yt-dlp_macos"), None);
    }

    /// Serves a release of `binary` whose checksum file is signed by `signer`; verifies against `public`.
    fn release_of(
        binary: &[u8],
        listed: &str,
        signer: &SignedSecretKey,
        public: SignedPublicKey,
    ) -> (Release, Arc<Mutex<Vec<String>>>) {
        let asset = YT_DLP.as_ref().unwrap().asset;
        let sums = format!("{listed}  {asset}\n").into_bytes();
        let (base, log) = serve(vec![
            ("SHA2-256SUMS.sig".to_owned(), sign(signer, &sums)),
            ("SHA2-256SUMS".to_owned(), sums),
            (asset.to_owned(), binary.to_vec()),
        ]);
        (Release { base, key: public }, log)
    }

    #[test]
    fn installs_a_verified_yt_dlp_and_reuses_it() {
        if YT_DLP.is_none() {
            return;
        }
        let (secret, public) = throwaway_key();
        let binary = b"pretend yt-dlp".to_vec();
        let (release, log) = release_of(&binary, &sha256_hex(&binary), &secret, public);
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path());
        let asset = YT_DLP.as_ref().unwrap().asset;

        let path = yt_dlp(&cache, &release, false, &mut |_| {}).unwrap();

        assert_eq!(fs::read(&path).unwrap(), binary);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o111,
                0o111
            );
        }
        assert_eq!(requests(&log, "GET", asset), 1);

        // A cached copy needs no network.
        let before = log.lock().unwrap().len();
        yt_dlp(&cache, &release, false, &mut |_| {}).unwrap();
        assert_eq!(log.lock().unwrap().len(), before);

        // Refreshing re-checks the signed sums but does not fetch an identical binary again.
        yt_dlp(&cache, &release, true, &mut |_| {}).unwrap();
        assert_eq!(requests(&log, "GET", "SHA2-256SUMS"), 2);
        assert_eq!(requests(&log, "GET", asset), 1);
    }

    #[test]
    fn a_new_release_replaces_the_cached_binary() {
        if YT_DLP.is_none() {
            return;
        }
        let (secret, public) = throwaway_key();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path());
        let old = b"old yt-dlp".to_vec();
        let (release, _) = release_of(&old, &sha256_hex(&old), &secret, public.clone());
        let path = yt_dlp(&cache, &release, false, &mut |_| {}).unwrap();

        let new = b"new yt-dlp, different length".to_vec();
        let (release, _) = release_of(&new, &sha256_hex(&new), &secret, public);
        yt_dlp(&cache, &release, true, &mut |_| {}).unwrap();

        assert_eq!(fs::read(&path).unwrap(), new);
    }

    #[test]
    fn a_bad_signature_stops_before_the_binary_is_fetched() {
        if YT_DLP.is_none() {
            return;
        }
        let (_, trusted) = throwaway_key();
        let (attacker, _) = throwaway_key();
        let binary = b"malware".to_vec();
        let (release, log) = release_of(&binary, &sha256_hex(&binary), &attacker, trusted);
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path());

        let err = yt_dlp(&cache, &release, false, &mut |_| {}).unwrap_err();

        assert_eq!(err.kind(), ErrorKind::Download);
        assert!(!cache.tools().join("yt-dlp").exists());
        let asset = YT_DLP.as_ref().unwrap().asset;
        assert_eq!(requests(&log, "GET", asset), 0);
    }

    #[test]
    fn a_binary_that_misses_its_signed_hash_is_not_installed() {
        if YT_DLP.is_none() {
            return;
        }
        let (secret, public) = throwaway_key();
        let (release, _) = release_of(b"tampered", &sha256_hex(b"genuine"), &secret, public);
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path());

        let err = yt_dlp(&cache, &release, false, &mut |_| {}).unwrap_err();

        assert_eq!(err.kind(), ErrorKind::Download);
        let dest = cache
            .tools()
            .join("yt-dlp")
            .join(YT_DLP.as_ref().unwrap().local);
        assert!(!dest.exists());
    }

    #[test]
    fn deno_and_ffmpeg_pins_are_well_formed() {
        for build in [&DENO, &FFMPEG].into_iter().flatten() {
            assert_eq!(build.sha256.len(), 64);
            assert!(
                build
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            );
            assert!(build.size > 1_000_000);
            assert!(
                [".zip", ".tar.xz"]
                    .iter()
                    .any(|e| build.archive.ends_with(e))
            );
        }
    }

    const FFMPEG_ZIP: &str = "ffmpeg.zip";

    fn ffmpeg_zip() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for name in ["bin/ffmpeg", "bin/avutil.dll", "bin/ffplay", "doc/x.dll"] {
            let name = if name.ends_with(".dll") {
                format!("build/{name}")
            } else {
                format!("build/{}", exe_name(name))
            };
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"pretend").unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// A pin whose release serves `served` and expects the hash of `listed`.
    fn ffmpeg_pin(served: &[u8], listed: &[u8]) -> (FfmpegPin, Arc<Mutex<Vec<String>>>) {
        let (release, log) = serve(vec![(FFMPEG_ZIP.to_owned(), served.to_vec())]);
        let build = PinnedBuild {
            archive: FFMPEG_ZIP,
            sha256: sha256_hex(listed).leak(),
            size: served.len() as u64,
            exe: exe_name("ffmpeg").leak(),
        };
        let pin = FfmpegPin {
            release,
            build: Some(build),
        };
        (pin, log)
    }

    #[test]
    fn ffmpeg_comes_from_path_then_the_cache_then_a_download() {
        let zip = ffmpeg_zip();
        let (pin, log) = ffmpeg_pin(&zip, &zip);
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path());
        let on_path = tempfile::tempdir().unwrap();
        let path_var = Some(on_path.path().as_os_str());

        assert_eq!(
            pin.find(&cache, path_var),
            Ffmpeg::Download(zip.len() as u64)
        );
        let fetched = pin.resolve(&cache, path_var, &mut |_| {}).unwrap().unwrap();

        assert!(fetched.starts_with(cache.tools()));
        let mut kept: Vec<_> = fs::read_dir(fetched.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        kept.sort();
        assert_eq!(kept, ["avutil.dll".to_owned(), exe_name("ffmpeg")]);

        assert_eq!(pin.find(&cache, path_var), Ffmpeg::Cached(fetched.clone()));
        pin.resolve(&cache, path_var, &mut |_| {}).unwrap();
        assert_eq!(requests(&log, "GET", FFMPEG_ZIP), 1);

        let system = on_path.path().join(exe_name("ffmpeg"));
        fs::write(&system, b"system ffmpeg").unwrap();
        assert_eq!(pin.find(&cache, path_var), Ffmpeg::OnPath(system.clone()));
        assert_eq!(
            pin.resolve(&cache, path_var, &mut |_| {}).unwrap(),
            Some(system)
        );
    }

    #[test]
    fn an_ffmpeg_that_misses_its_pinned_hash_is_not_installed() {
        let (pin, _) = ffmpeg_pin(&ffmpeg_zip(), b"genuine");
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path());

        let err = pin.resolve(&cache, None, &mut |_| {}).unwrap_err();

        assert_eq!(err.kind(), ErrorKind::Download);
        assert!(!cache.tools().join(ffmpeg_dir()).exists());
    }

    #[test]
    fn without_a_pinned_build_only_path_is_used() {
        let pin = FfmpegPin {
            release: String::new(),
            build: None,
        };
        let cache = Cache::new("unused");
        assert_eq!(pin.find(&cache, None), Ffmpeg::Unavailable);
        assert_eq!(pin.resolve(&cache, None, &mut |_| {}).unwrap(), None);
    }
}
