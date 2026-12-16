//! Downloads against a tiny in-process HTTP server; no network.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use riff_stem_runtime::{ErrorKind, Event, download};
use sha2::{Digest, Sha256};

struct Server {
    url: String,
    /// The Range header of each request, in arrival order.
    requests: Arc<Mutex<Vec<Option<String>>>>,
}

fn serve(body: Vec<u8>, honour_range: bool) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.bin", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&requests);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let range = read_range_header(&stream);
            seen.lock().unwrap().push(range.clone());
            respond(stream, &body, honour_range.then_some(range).flatten());
        }
    });
    Server { url, requests }
}

fn read_range_header(stream: &TcpStream) -> Option<String> {
    let mut range = None;
    for line in BufReader::new(stream).lines() {
        let line = line.unwrap();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("range")
        {
            range = Some(value.trim().to_owned());
        }
    }
    range
}

fn respond(mut stream: TcpStream, body: &[u8], range: Option<String>) {
    let start = range.and_then(|r| {
        r.strip_prefix("bytes=")?
            .strip_suffix('-')?
            .parse::<usize>()
            .ok()
    });
    let head = match start {
        Some(start) => format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len() - 1,
            body.len(),
            body.len() - start
        ),
        None => format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        ),
    };
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body[start.unwrap_or(0)..]);
}

fn payload() -> Vec<u8> {
    (0..3 * 1024 * 1024 + 123)
        .map(|i| (i * 31 % 251) as u8)
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn part_of(dest: &Path) -> std::path::PathBuf {
    dest.with_file_name("model.bin.part")
}

#[test]
fn downloads_verifies_and_reports_progress() {
    let body = payload();
    let server = serve(body.clone(), true);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("models").join("model.bin");
    let mut events = Vec::new();

    let path = download(
        &server.url,
        &dest,
        &sha256_hex(&body),
        body.len() as u64,
        "test model",
        &mut |e| events.push(e),
    )
    .unwrap();

    assert_eq!(path, dest);
    assert_eq!(fs::read(&dest).unwrap(), body);
    assert!(!part_of(&dest).exists());
    assert_eq!(*server.requests.lock().unwrap(), vec![None]);
    assert!(events.len() >= 2, "expected periodic plus final events");
    assert_eq!(
        events.last(),
        Some(&Event::Download {
            what: "test model".into(),
            done: body.len() as u64,
            total: body.len() as u64
        })
    );
}

#[test]
fn resumes_from_a_partial_file_with_a_range_request() {
    let body = payload();
    let server = serve(body.clone(), true);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.bin");
    let cut = 1024 * 1024;
    fs::write(part_of(&dest), &body[..cut]).unwrap();
    let mut first_done = None;

    download(
        &server.url,
        &dest,
        &sha256_hex(&body),
        body.len() as u64,
        "m",
        &mut |e| {
            if let Event::Download { done, .. } = e {
                first_done.get_or_insert(done);
            }
        },
    )
    .unwrap();

    assert_eq!(fs::read(&dest).unwrap(), body);
    assert_eq!(
        *server.requests.lock().unwrap(),
        vec![Some(format!("bytes={cut}-"))]
    );
    assert!(
        first_done.unwrap() > cut as u64,
        "progress counts resumed bytes"
    );
}

#[test]
fn restarts_from_zero_when_the_server_ignores_range() {
    let body = payload();
    let server = serve(body.clone(), false);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.bin");
    fs::write(part_of(&dest), &body[..1024 * 1024]).unwrap();

    download(
        &server.url,
        &dest,
        &sha256_hex(&body),
        body.len() as u64,
        "m",
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(fs::read(&dest).unwrap(), body);
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[test]
fn discards_a_partial_file_longer_than_the_expected_size() {
    let body = payload();
    let server = serve(body.clone(), true);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.bin");
    fs::write(part_of(&dest), vec![0u8; body.len() + 10]).unwrap();

    download(
        &server.url,
        &dest,
        &sha256_hex(&body),
        body.len() as u64,
        "m",
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(fs::read(&dest).unwrap(), body);
    assert_eq!(*server.requests.lock().unwrap(), vec![None]);
}

#[test]
fn hash_mismatch_removes_the_partial_file_and_fails_as_download() {
    let body = payload();
    let server = serve(body.clone(), true);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.bin");

    let err = download(
        &server.url,
        &dest,
        &sha256_hex(b"other"),
        body.len() as u64,
        "m",
        &mut |_| {},
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Download);
    assert!(!part_of(&dest).exists());
    assert!(!dest.exists());
}

#[test]
fn a_valid_existing_file_skips_the_network() {
    let body = payload();
    let server = serve(body.clone(), true);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("model.bin");
    fs::write(&dest, &body).unwrap();
    let mut events = 0;

    download(
        &server.url,
        &dest,
        &sha256_hex(&body),
        body.len() as u64,
        "m",
        &mut |_| events += 1,
    )
    .unwrap();

    assert!(server.requests.lock().unwrap().is_empty());
    assert_eq!(events, 0);
}

#[test]
fn http_error_status_fails_as_download() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/missing", listener.local_addr().unwrap());
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            read_range_header(&stream);
            let _ = stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
        }
    });
    let dir = tempfile::tempdir().unwrap();

    let err = download(
        &url,
        &dir.path().join("x.bin"),
        &sha256_hex(b""),
        5,
        "m",
        &mut |_| {},
    )
    .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Download);
    assert!(err.to_string().contains("404"), "{err}");
}
