//! Unpacks the library files out of downloaded archives into a directory that appears atomically.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::process::Stdio;

use crate::{Error, Result, hidden_command};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Zip,
    TarGz,
    /// Decompressed by the system's `xz`, which every Linux distribution ships.
    TarXz,
}

impl Format {
    /// From the archive's file name: `.zip` and `.whl` are zips, `.tar.xz` is one, anything else is a gzipped tar.
    pub(crate) fn of(name: &str) -> Self {
        if name.ends_with(".zip") || name.ends_with(".whl") {
            Self::Zip
        } else if name.ends_with(".tar.xz") {
            Self::TarXz
        } else {
            Self::TarGz
        }
    }
}

/// Copies every regular file of `archive` whose in-archive path passes `keep` into `dest`, flat, by file name.
/// Two kept entries with the same file name are an error. Returns how many files were written.
pub(crate) fn extract(
    archive: &Path,
    format: Format,
    dest: &Path,
    keep: &dyn Fn(&str) -> bool,
    what: &str,
) -> Result<usize> {
    let file = File::open(archive).map_err(|e| Error::io(archive, e))?;
    let mut written = 0;
    let mut write = |entry_path: &str, reader: &mut dyn Read| -> Result<()> {
        let Some(name) = entry_path.rsplit('/').next().filter(|n| !n.is_empty()) else {
            return Ok(());
        };
        let target = dest.join(name);
        let mut out = File::create_new(&target).map_err(|e| Error::io(&target, e))?;
        io::copy(reader, &mut out).map_err(|e| broken(what, e.to_string()))?;
        written += 1;
        Ok(())
    };
    match format {
        Format::Zip => {
            let mut zip = zip::ZipArchive::new(file).map_err(|e| broken(what, e.to_string()))?;
            for index in 0..zip.len() {
                let mut entry = zip
                    .by_index(index)
                    .map_err(|e| broken(what, e.to_string()))?;
                let path = entry
                    .name()
                    .map_err(|e| broken(what, e.to_string()))?
                    .into_owned();
                if entry.is_file() && keep(&path) {
                    write(&path, &mut entry)?;
                }
            }
        }
        Format::TarGz => {
            let mut stream = flate2::read::GzDecoder::new(file);
            unpack_tar(&mut stream, keep, &mut write, what)?;
        }
        Format::TarXz => {
            let mut xz = hidden_command("xz")
                .args(["--decompress", "--stdout"])
                .stdin(file)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| broken(what, format!("cannot run xz: {e}")))?;
            let mut stream = xz.stdout.take().expect("stdout is piped");
            let unpacked = unpack_tar(&mut stream, keep, &mut write, what);
            // The tar reader stops at its end marker; xz must be read to the end to exit cleanly.
            let drained = io::copy(&mut stream, &mut io::sink());
            drop(stream);
            let status = xz.wait().map_err(|e| broken(what, e.to_string()))?;
            unpacked?;
            drained.map_err(|e| broken(what, e.to_string()))?;
            if !status.success() {
                return Err(broken(what, format!("xz failed: {status}")));
            }
        }
    }
    Ok(written)
}

fn unpack_tar(
    stream: &mut dyn Read,
    keep: &dyn Fn(&str) -> bool,
    write: &mut dyn FnMut(&str, &mut dyn Read) -> Result<()>,
    what: &str,
) -> Result<()> {
    let mut tar = tar::Archive::new(stream);
    for entry in tar.entries().map_err(|e| broken(what, e.to_string()))? {
        let mut entry = entry.map_err(|e| broken(what, e.to_string()))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| broken(what, e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        if keep(&path) {
            write(&path, &mut entry)?;
        }
    }
    Ok(())
}

/// Fills `dest` through a sibling temp directory and renames it into place, so `dest` existing means complete.
pub(crate) fn install(dest: &Path, fill: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let mut temp_name = dest.as_os_str().to_owned();
    temp_name.push(format!(".tmp-{}", std::process::id()));
    let temp = Path::new(&temp_name);
    remove_dir_quietly(temp);
    fs::create_dir_all(temp).map_err(|e| Error::io(temp, e))?;
    if let Err(e) = fill(temp) {
        remove_dir_quietly(temp);
        return Err(e);
    }
    match fs::rename(temp, dest) {
        Ok(()) => Ok(()),
        // Another process installed the same set first; its copy is as good as ours.
        Err(_) if dest.is_dir() => {
            remove_dir_quietly(temp);
            Ok(())
        }
        Err(e) => {
            remove_dir_quietly(temp);
            Err(Error::io(dest, e))
        }
    }
}

/// Last path component of a URL: the archive's file name.
pub(crate) fn file_name(url: &str) -> &str {
    url.rsplit('/').next().unwrap_or(url)
}

fn broken(what: &str, reason: String) -> Error {
    Error::Extract {
        what: what.to_owned(),
        reason,
    }
}

// Leftovers of a failed install are harmless: the next attempt clears them first.
fn remove_dir_quietly(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn zip_with(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, body) in entries {
            zip.start_file(*name, options).unwrap();
            zip.write_all(body).unwrap();
        }
        zip.finish().unwrap();
    }

    fn tgz_with(path: &Path, entries: &[(&str, &[u8])]) {
        let gz =
            flate2::write::GzEncoder::new(File::create(path).unwrap(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (name, body) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, name, *body).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    fn in_lib(path: &str) -> bool {
        path.ends_with(".dll") && path.contains("/lib/")
    }

    #[test]
    fn zip_keeps_only_matching_files_flat() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        zip_with(
            &archive,
            &[
                ("pkg/lib/onnxruntime.dll", b"ort"),
                ("pkg/lib/onnxruntime.pdb", b"debug"),
                ("pkg/include/onnxruntime.h", b"h"),
            ],
        );
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        assert_eq!(
            extract(&archive, Format::Zip, &out, &in_lib, "a").unwrap(),
            1
        );
        assert_eq!(fs::read(out.join("onnxruntime.dll")).unwrap(), b"ort");
        assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
    }

    #[test]
    fn tar_gz_keeps_only_matching_files_flat() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.tgz");
        tgz_with(
            &archive,
            &[
                ("pkg/lib/a.dll", b"a"),
                ("pkg/lib/b.dll", b"bb"),
                ("pkg/README", b"r"),
            ],
        );
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        assert_eq!(
            extract(&archive, Format::TarGz, &out, &in_lib, "a").unwrap(),
            2
        );
        assert_eq!(fs::read(out.join("b.dll")).unwrap(), b"bb");
    }

    #[test]
    fn tar_xz_keeps_only_matching_files_flat() {
        if hidden_command("xz").arg("--version").output().is_err() {
            eprintln!("skip: xz not on PATH");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let tar = dir.path().join("a.tar");
        let mut builder = tar::Builder::new(File::create(&tar).unwrap());
        for (name, body) in [("pkg/lib/a.dll", b"a"), ("pkg/README", b"r")] {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_cksum();
            builder
                .append_data(&mut header, name, body.as_slice())
                .unwrap();
        }
        builder.into_inner().unwrap();
        assert!(hidden_command("xz").arg(&tar).status().unwrap().success());
        let archive = dir.path().join("a.tar.xz");
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();

        assert_eq!(Format::of("a.tar.xz"), Format::TarXz);
        assert_eq!(
            extract(&archive, Format::TarXz, &out, &in_lib, "a").unwrap(),
            1
        );
        assert_eq!(fs::read(out.join("a.dll")).unwrap(), b"a");

        fs::write(&archive, b"not xz").unwrap();
        let err = extract(&archive, Format::TarXz, &out, &in_lib, "a").unwrap_err();
        assert!(matches!(err, Error::Extract { .. }));
    }

    #[test]
    fn duplicate_file_names_are_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        zip_with(&archive, &[("x/lib/a.dll", b"1"), ("y/lib/a.dll", b"2")]);
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        assert!(extract(&archive, Format::Zip, &out, &in_lib, "a").is_err());
    }

    #[test]
    fn corrupt_archive_is_an_extract_error() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        fs::write(&archive, b"not a zip").unwrap();
        let err = extract(&archive, Format::Zip, dir.path(), &in_lib, "a").unwrap_err();
        assert!(matches!(err, Error::Extract { .. }));
        assert_eq!(err.kind(), crate::ErrorKind::Download);
    }

    #[test]
    fn failed_install_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("set");
        let result = install(&dest, |temp| {
            fs::write(temp.join("half"), b"x").unwrap();
            Err(Error::Extract {
                what: "t".into(),
                reason: "boom".into(),
            })
        });
        assert!(result.is_err());
        assert!(!dest.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn install_renames_into_place() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("set");
        install(&dest, |temp| {
            fs::write(temp.join("lib"), b"x").map_err(|e| Error::io(temp, e))
        })
        .unwrap();
        assert_eq!(fs::read(dest.join("lib")).unwrap(), b"x");
    }
}
