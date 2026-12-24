//! Audio source: runs yt-dlp and hands back its stdout. sstem has no media download code of its own (P19).

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};

use crate::{Cache, Error, Event, Result, hidden_command};

/// Audio the first read waits for, so a failure that only shows once the media URL is fetched (HTTP 403) can
/// still be retried before the caller sees a stream.
const FIRST_READ: usize = 16 * 1024;
/// AAC and MP3 first: sstem decodes them itself, while YouTube's best audio is Opus, which needs ffmpeg.
const FORMAT: &str = "bestaudio[acodec^=mp4a]/bestaudio[acodec=mp3]/bestaudio";
/// Most of yt-dlp's stderr kept; only its last `ERROR` line is reported.
const STDERR_LIMIT: u64 = 1 << 20;

/// What yt-dlp reports about a source before the audio starts.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceMeta {
    pub url: String,
    pub title: String,
    /// Seconds; absent for live streams.
    pub duration: Option<f64>,
}

type Updater = Box<dyn Fn(&mut dyn FnMut(Event)) -> Result<()>>;

/// A resolved yt-dlp (and deno) ready to open sources.
pub struct YtDlp {
    program: PathBuf,
    deno: Option<PathBuf>,
    /// Present only for the managed binary: replaces it with the latest verified release.
    updater: Option<Updater>,
}

impl YtDlp {
    /// `override_path` (the `--yt-dlp` flag) is used as is, with no downloads. Otherwise, with the
    /// `managed-tools` feature, the verified copy in the cache (fetched when missing) plus a managed deno;
    /// without it, `yt-dlp` from PATH.
    pub fn resolve(
        cache: &Cache,
        override_path: Option<&Path>,
        events: &mut dyn FnMut(Event),
    ) -> Result<Self> {
        match override_path {
            Some(path) => Ok(Self::unmanaged(path)),
            None => Self::default_tool(cache, events),
        }
    }

    fn unmanaged(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            deno: None,
            updater: None,
        }
    }

    #[cfg(feature = "managed-tools")]
    fn default_tool(cache: &Cache, events: &mut dyn FnMut(Event)) -> Result<Self> {
        use crate::tools::{self, Release};

        let program = tools::yt_dlp(cache, &Release::latest()?, false, events)?;
        let deno = tools::deno(cache, events)?;
        let cache = cache.clone();
        Ok(Self {
            program,
            deno: Some(deno),
            updater: Some(Box::new(move |events| {
                tools::yt_dlp(&cache, &Release::latest()?, true, events).map(|_| ())
            })),
        })
    }

    #[cfg(not(feature = "managed-tools"))]
    fn default_tool(_cache: &Cache, _events: &mut dyn FnMut(Event)) -> Result<Self> {
        Ok(Self::unmanaged("yt-dlp"))
    }

    /// Reads `url`'s metadata, then starts streaming its audio (see `FORMAT`). An extraction failure or HTTP 403 updates
    /// the managed yt-dlp once and retries once; any other failure, or a second one, is a `Source` error.
    pub fn open(
        &self,
        url: &str,
        events: &mut dyn FnMut(Event),
    ) -> Result<(SourceMeta, impl Read + use<>)> {
        match self.try_open(url) {
            Err(first) if first.retryable => {
                let Some(update) = &self.updater else {
                    return Err(first.into_error());
                };
                update(events).map_err(|e| Error::Source {
                    reason: format!("{}; updating yt-dlp failed: {e}", first.reason),
                })?;
                self.try_open(url).map_err(Failure::into_error)
            }
            other => other.map_err(Failure::into_error),
        }
    }

    fn try_open(&self, url: &str) -> std::result::Result<(SourceMeta, AudioStream), Failure> {
        let meta = self.metadata(url)?;
        let stream = self.stream(url)?;
        Ok((meta, stream))
    }

    fn command(&self) -> Command {
        let mut command = hidden_command(&self.program);
        command
            .args(["--no-warnings", "--no-playlist", "--playlist-items", "1"])
            .stdin(Stdio::null());
        if let Some(deno) = &self.deno {
            command
                .arg("--js-runtimes")
                .arg(format!("deno:{}", deno.display()));
        }
        command
    }

    /// Extraction errors show here, before any audio is fetched.
    fn metadata(&self, url: &str) -> std::result::Result<SourceMeta, Failure> {
        let output = self
            .command()
            .args(["--print", "%(duration|)s %(title)s", "--"])
            .arg(url)
            .output()
            .map_err(|e| Failure::spawn(&self.program, &e))?;
        if !output.status.success() {
            return Err(Failure::from_exit(
                output.status,
                &String::from_utf8_lossy(&output.stderr),
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let line = stdout.trim_end_matches(['\r', '\n']);
        let (duration, title) = line
            .split_once(' ')
            .ok_or_else(|| Failure::fatal(format!("unexpected yt-dlp output: {line:?}")))?;
        Ok(SourceMeta {
            url: url.to_owned(),
            title: title.to_owned(),
            duration: duration.parse().ok(),
        })
    }

    fn stream(&self, url: &str) -> std::result::Result<AudioStream, Failure> {
        let mut child = self
            .command()
            .args(["--quiet", "--no-progress", "-f", FORMAT, "-o", "-", "--"])
            .arg(url)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Failure::spawn(&self.program, &e))?;
        let mut stdout = child.stdout.take().ok_or_else(Failure::no_pipe)?;
        let stderr = child.stderr.take().ok_or_else(Failure::no_pipe)?;
        let stderr = thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stderr.take(STDERR_LIMIT).read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        });

        let mut head = vec![0; FIRST_READ];
        let n = stdout
            .read(&mut head)
            .map_err(|e| Failure::fatal(format!("cannot read yt-dlp output: {e}")))?;
        head.truncate(n);
        let mut stream = AudioStream {
            child,
            stdout,
            head,
            pos: 0,
            stderr: Some(stderr),
            finished: false,
        };
        if n == 0 {
            stream.finished = true;
            return match stream.exit_failure() {
                Some(failure) => Err(failure),
                None => Err(Failure::fatal("yt-dlp produced no audio".to_owned())),
            };
        }
        Ok(stream)
    }
}

/// yt-dlp's stdout. Reaching its end checks the exit status, so a download cut short is an error, not a short file.
struct AudioStream {
    child: Child,
    stdout: ChildStdout,
    head: Vec<u8>,
    pos: usize,
    stderr: Option<JoinHandle<String>>,
    finished: bool,
}

impl AudioStream {
    /// Waits for the exited process; `None` when it succeeded.
    fn exit_failure(&mut self) -> Option<Failure> {
        let status = match self.child.wait() {
            Ok(status) => status,
            Err(e) => return Some(Failure::fatal(format!("cannot wait for yt-dlp: {e}"))),
        };
        let stderr = self
            .stderr
            .take()
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default();
        (!status.success()).then(|| Failure::from_exit(status, &stderr))
    }
}

impl Read for AudioStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.head.len() {
            let n = buf.len().min(self.head.len() - self.pos);
            buf[..n].copy_from_slice(&self.head[self.pos..self.pos + n]);
            self.pos += n;
            return Ok(n);
        }
        if self.finished {
            return Ok(0);
        }
        let n = self.stdout.read(buf)?;
        if n == 0 {
            self.finished = true;
            if let Some(failure) = self.exit_failure() {
                return Err(io::Error::other(failure.reason));
            }
        }
        Ok(n)
    }
}

impl Drop for AudioStream {
    fn drop(&mut self) {
        if !self.finished {
            // Abandoned mid-stream: stop yt-dlp instead of letting it download to a closed pipe.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// One failed attempt, and whether updating yt-dlp could fix it.
struct Failure {
    reason: String,
    retryable: bool,
}

impl Failure {
    fn fatal(reason: String) -> Self {
        Self {
            reason,
            retryable: false,
        }
    }

    fn spawn(program: &Path, error: &io::Error) -> Self {
        Self::fatal(format!("cannot run {}: {error}", program.display()))
    }

    fn no_pipe() -> Self {
        Self::fatal("cannot capture yt-dlp output".to_owned())
    }

    /// Site changes (extraction errors) and expired or blocked media URLs (403) are what a newer yt-dlp fixes.
    fn from_exit(status: ExitStatus, stderr: &str) -> Self {
        let lower = stderr.to_ascii_lowercase();
        let retryable = ["http error 403", "unable to extract", "extraction failed"]
            .iter()
            .any(|marker| lower.contains(marker));
        let reason = stderr
            .lines()
            .rev()
            .find(|line| line.starts_with("ERROR"))
            .map(str::to_owned)
            .unwrap_or_else(|| format!("yt-dlp exited with {status}"));
        Self { reason, retryable }
    }

    fn into_error(self) -> Error {
        Error::Source {
            reason: self.reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::rc::Rc;

    use super::*;
    use crate::ErrorKind;

    const URL: &str = "https://example.test/watch?v=1";

    /// A fake yt-dlp (`tests/support/fake-yt-dlp.rs`) in a new directory, whose behaviour `mode` picks. It is linked
    /// rather than copied: Linux refuses to run a file while any process holds it open for writing, and a test forking
    /// in parallel inherits a copy's handle.
    fn fake(mode: &str) -> (tempfile::TempDir, PathBuf) {
        let suffix = std::env::consts::EXE_SUFFIX;
        let name = format!("fake-yt-dlp{suffix}");
        // Unit tests do not get CARGO_BIN_EXE_*, so search upwards for the built bin next to the test binaries.
        let built = std::env::current_exe()
            .unwrap()
            .ancestors()
            .map(|d| d.join(&name))
            .find(|p| p.is_file())
            .expect("fake-yt-dlp not built (run plain `cargo test -p sstem-runtime`)");
        // Next to the built fake: a hard link cannot cross filesystems.
        let dir = tempfile::tempdir_in(built.parent().unwrap()).unwrap();
        let program = dir.path().join(format!("yt-dlp{suffix}"));
        fs::hard_link(&built, &program).unwrap();
        fs::write(program.with_extension("mode"), mode).unwrap();
        (dir, program)
    }

    /// A managed-style YtDlp whose "update" switches the fake to `after` and counts its calls.
    fn managed(program: &Path, after: &str) -> (YtDlp, Rc<Cell<u32>>) {
        let updates = Rc::new(Cell::new(0));
        let counted = Rc::clone(&updates);
        let mode_file = program.with_extension("mode");
        let after = after.to_owned();
        let yt_dlp = YtDlp {
            program: program.to_path_buf(),
            deno: None,
            updater: Some(Box::new(move |_| {
                counted.set(counted.get() + 1);
                fs::write(&mode_file, &after).unwrap();
                Ok(())
            })),
        };
        (yt_dlp, updates)
    }

    #[test]
    fn a_403_updates_once_and_the_retry_succeeds() {
        let (_dir, program) = fake("403");
        let (yt_dlp, updates) = managed(&program, "ok");

        let (meta, mut stream) = yt_dlp.open(URL, &mut |_| {}).unwrap();

        assert_eq!(meta.title, "Fake Title");
        assert_eq!(stream.read(&mut [0; 8]).unwrap(), 8);
        assert_eq!(updates.get(), 1);
    }

    #[test]
    fn a_403_while_streaming_is_retried_too() {
        let (_dir, program) = fake("stream-403");
        let (yt_dlp, updates) = managed(&program, "ok");

        assert!(yt_dlp.open(URL, &mut |_| {}).is_ok());
        assert_eq!(updates.get(), 1);
    }

    #[test]
    fn a_second_failure_after_the_update_is_a_source_error() {
        let (_dir, program) = fake("403");
        let (yt_dlp, updates) = managed(&program, "403");

        let err = yt_dlp.open(URL, &mut |_| {}).err().unwrap();

        assert_eq!(err.kind(), ErrorKind::Source);
        assert_eq!(updates.get(), 1, "one update, one retry, no more");
        let calls = fs::read_to_string(program.with_extension("args")).unwrap();
        assert_eq!(calls.lines().count(), 2, "{calls}");
    }

    #[test]
    fn an_extractor_error_is_retried_but_an_unsupported_url_is_not() {
        let (_dir, program) = fake("extractor");
        let (yt_dlp, updates) = managed(&program, "ok");
        assert!(yt_dlp.open(URL, &mut |_| {}).is_ok());
        assert_eq!(updates.get(), 1);

        fs::write(program.with_extension("mode"), "unsupported").unwrap();
        let err = yt_dlp.open(URL, &mut |_| {}).err().unwrap();
        assert_eq!(err.kind(), ErrorKind::Source);
        assert_eq!(
            updates.get(),
            1,
            "no update for an error a newer yt-dlp cannot fix"
        );
    }

    #[test]
    fn a_failed_update_is_reported_with_the_original_failure() {
        let (_dir, program) = fake("403");
        let yt_dlp = YtDlp {
            program,
            deno: None,
            updater: Some(Box::new(|_| {
                Err(Error::Download {
                    what: "yt-dlp.exe".to_owned(),
                    reason: "offline".to_owned(),
                })
            })),
        };

        let err = yt_dlp.open(URL, &mut |_| {}).err().unwrap();

        assert_eq!(err.kind(), ErrorKind::Source);
        let message = err.to_string();
        assert!(
            message.contains("HTTP Error 403") && message.contains("offline"),
            "{message}"
        );
    }

    #[test]
    fn a_managed_deno_is_passed_by_path() {
        let (dir, program) = fake("ok");
        let deno = dir.path().join("deno-bin");
        let yt_dlp = YtDlp {
            program: program.clone(),
            deno: Some(deno.clone()),
            updater: None,
        };

        yt_dlp.open(URL, &mut |_| {}).unwrap();

        let calls = fs::read_to_string(program.with_extension("args")).unwrap();
        let flag = format!("--js-runtimes deno:{}", deno.display());
        assert!(calls.lines().all(|c| c.contains(&flag)), "{calls}");
    }
}
