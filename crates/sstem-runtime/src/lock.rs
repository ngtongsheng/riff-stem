use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::{Cache, Error, Event, Result};

const POLL: Duration = Duration::from_millis(200);

/// Exclusive hold on one device across processes (D10). Dropping releases it and removes the queue ticket.
///
/// `locks/<device>.lock` is the device lock. Each waiter also holds an exclusive lock on its own ticket in
/// `locks/<device>.queue/`; the ticket name is `<unix nanos, zero padded>-<pid>`, so name order is arrival order.
/// Creation time stands in for a counter file: no second lock to coordinate, and a killed process only leaves a
/// ticket whose lock the OS already released, which the next scan removes.
#[derive(Debug)]
pub struct DeviceLock {
    // Declared first so the device is released before the ticket is dropped.
    device: File,
    ticket: Option<File>,
    ticket_path: PathBuf,
}

impl DeviceLock {
    /// Blocks until this process holds `device_key`. Emits `Queued` whenever the number of live tickets ahead
    /// changes and is not zero.
    pub fn acquire(cache: &Cache, device_key: &str, events: &mut dyn FnMut(Event)) -> Result<Self> {
        let locks = cache.locks();
        let queue = locks.join(format!("{device_key}.queue"));
        fs::create_dir_all(&queue).map_err(|e| Error::io(&queue, e))?;
        let device_path = locks.join(format!("{device_key}.lock"));
        let device = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&device_path)
            .map_err(|e| Error::io(&device_path, e))?;

        let (ticket, ticket_path) = take_ticket(&queue)?;
        let own = DeviceLock {
            device,
            ticket: Some(ticket),
            ticket_path,
        };
        // Any early return below drops `own`, which removes the ticket.
        let own_name = file_name(&own.ticket_path);
        let mut announced = None;
        loop {
            let ahead = live_tickets_before(&queue, &own_name)?;
            if ahead > 0 {
                if announced != Some(ahead) {
                    announced = Some(ahead);
                    events(Event::Queued { position: ahead });
                }
            } else if try_lock(&own.device, &device_path)? {
                return Ok(own);
            }
            thread::sleep(POLL);
        }
    }
}

impl Drop for DeviceLock {
    fn drop(&mut self) {
        drop(self.ticket.take());
        let _ = fs::remove_file(&self.ticket_path);
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn try_lock(file: &File, path: &Path) -> Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) => Err(Error::io(path, e)),
    }
}

/// Creates a ticket and locks it. A scanner can find the file unlocked in the instant between create and lock and
/// delete it as stale, so the ticket must still exist once the lock is held.
fn take_ticket(queue: &Path) -> Result<(File, PathBuf)> {
    loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = queue.join(format!("{nanos:024}-{}", std::process::id()));
        let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(Error::io(&path, e)),
        };
        file.lock().map_err(|e| Error::io(&path, e))?;
        if fs::metadata(&path).is_ok() {
            return Ok((file, path));
        }
    }
}

/// Counts tickets named before `own_name` whose lock is held; unlocked ones belong to dead processes and are removed.
fn live_tickets_before(queue: &Path, own_name: &str) -> Result<usize> {
    let entries = fs::read_dir(queue).map_err(|e| Error::io(queue, e))?;
    let mut live = 0;
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(queue, e))?;
        if entry.file_name().to_string_lossy().as_ref() >= own_name {
            continue;
        }
        let path = entry.path();
        let file = match OpenOptions::new().write(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(Error::io(&path, e)),
        };
        if try_lock(&file, &path)? {
            let _ = fs::remove_file(&path);
        } else {
            live += 1;
        }
    }
    Ok(live)
}
