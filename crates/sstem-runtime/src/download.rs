use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::{Error, Event, Result};

const PROGRESS_BYTES: u64 = 1 << 20;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest silence tolerated on the socket. Per read, not total: model files are gigabytes.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Downloads `url` to `dest` and returns `dest`.
///
/// Bytes land in `<dest>.part` first and resume with an HTTP Range request when a partial file exists. The
/// finished file must match `sha256` (hex) before the atomic rename; a mismatch deletes the partial file. A
/// `dest` that already matches `size` and `sha256` is returned without touching the network.
pub fn download(
    url: &str,
    dest: &Path,
    sha256: &str,
    size: u64,
    what: &str,
    events: &mut dyn FnMut(Event),
) -> Result<PathBuf> {
    if is_valid(dest, sha256, size)? {
        return Ok(dest.to_path_buf());
    }
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    let mut part_name = dest.as_os_str().to_owned();
    part_name.push(".part");
    let part = PathBuf::from(part_name);

    fill_part(url, &part, size, what, STALL_TIMEOUT, events)?;

    let got = sha256_file(&part)?;
    if !got.eq_ignore_ascii_case(sha256) {
        remove_quietly(&part);
        return Err(failed(
            what,
            format!("sha256 mismatch: expected {sha256}, got {got}"),
        ));
    }
    fs::rename(&part, dest).map_err(|e| Error::io(dest, e))?;
    Ok(dest.to_path_buf())
}

fn is_valid(path: &Path, sha256: &str, size: u64) -> Result<bool> {
    match fs::metadata(path) {
        Ok(meta) if meta.len() == size => Ok(sha256_file(path)?.eq_ignore_ascii_case(sha256)),
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// Brings `part` to exactly `size` bytes, resuming when the server honours Range.
fn fill_part(
    url: &str,
    part: &Path,
    size: u64,
    what: &str,
    stall_timeout: Duration,
    events: &mut dyn FnMut(Event),
) -> Result<()> {
    let mut start = match fs::metadata(part) {
        Ok(meta) if meta.len() <= size => meta.len(),
        Ok(_) => {
            remove_quietly(part);
            0
        }
        Err(_) => 0,
    };
    if start == size {
        return Ok(());
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(stall_timeout))
        .build()
        .into();

    loop {
        let mut request = agent.get(url);
        if start > 0 {
            request = request.header("Range", format!("bytes={start}-"));
        }
        let response = request.call().map_err(|e| failed(what, e.to_string()))?;
        match response.status().as_u16() {
            206 if range_start(&response) == Some(start) => {}
            200 => start = 0,
            // The partial file is no longer a valid prefix; start over.
            416 if start > 0 => {
                remove_quietly(part);
                start = 0;
                continue;
            }
            status => return Err(failed(what, format!("unexpected HTTP status {status}"))),
        }

        let mut file = if start > 0 {
            OpenOptions::new().append(true).open(part)
        } else {
            File::create(part)
        }
        .map_err(|e| Error::io(part, e))?;
        let mut body = response.into_body();
        return copy_body(
            &mut body.as_reader(),
            &mut file,
            part,
            start,
            size,
            what,
            events,
        );
    }
}

fn copy_body(
    body: &mut dyn Read,
    file: &mut File,
    part: &Path,
    start: u64,
    size: u64,
    what: &str,
    events: &mut dyn FnMut(Event),
) -> Result<()> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = start;
    let mut reported = done;
    let mut reported_at = Instant::now();
    loop {
        let n = body.read(&mut buf).map_err(|e| {
            failed(
                what,
                format!("connection lost at {done} of {size} bytes: {e}"),
            )
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| Error::io(part, e))?;
        done += n as u64;
        if done - reported >= PROGRESS_BYTES || reported_at.elapsed() >= PROGRESS_INTERVAL {
            events(Event::Download {
                what: what.to_owned(),
                done,
                total: size,
            });
            reported = done;
            reported_at = Instant::now();
        }
    }
    file.flush().map_err(|e| Error::io(part, e))?;
    events(Event::Download {
        what: what.to_owned(),
        done,
        total: size,
    });

    if done > size {
        remove_quietly(part);
        return Err(failed(
            what,
            format!("server sent {done} bytes, expected {size}"),
        ));
    }
    if done < size {
        // Keep the partial file so the next attempt resumes.
        return Err(failed(
            what,
            format!("stream ended at {done} of {size} bytes"),
        ));
    }
    Ok(())
}

fn range_start(response: &ureq::http::Response<ureq::Body>) -> Option<u64> {
    let value = response.headers().get("content-range")?.to_str().ok()?;
    value
        .strip_prefix("bytes ")?
        .split('-')
        .next()?
        .parse()
        .ok()
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|e| Error::io(path, e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| Error::io(path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn failed(what: &str, reason: String) -> Error {
    Error::Download {
        what: what.to_owned(),
        reason,
    }
}

// A leftover partial file is harmless: the next call truncates or resumes it.
fn remove_quietly(path: &Path) {
    let _ = fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    #[test]
    fn stalled_stream_fails_as_download_and_keeps_the_partial_file() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model.bin", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nhalf",
            );
            // Hold the socket open without sending the rest.
            thread::sleep(Duration::from_secs(5));
        });
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("model.bin.part");

        let started = Instant::now();
        let err = fill_part(
            &url,
            &part,
            100,
            "m",
            Duration::from_millis(300),
            &mut |_| {},
        )
        .unwrap_err();

        assert_eq!(err.kind(), crate::ErrorKind::Download);
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "did not time out"
        );
        assert_eq!(fs::read(&part).unwrap(), b"half");
    }
}
