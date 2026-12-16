//! Threads model separate processes here: file locks belong to the open handle, not the process, on both
//! Windows (LockFileEx) and Unix (flock).

use std::fs;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use riff_stem_runtime::{Cache, DeviceLock, Event};

const WAIT: Duration = Duration::from_secs(10);

type Seen = Arc<Mutex<Vec<Event>>>;

struct Waiter {
    seen: Seen,
    acquired: Receiver<()>,
    release: Sender<()>,
    thread: JoinHandle<()>,
}

/// Acquires on its own thread, reports when it holds the device, and keeps it until told to release.
fn spawn_waiter(cache: &Cache, key: &'static str) -> Waiter {
    let seen: Seen = Arc::default();
    let (acquired_tx, acquired) = mpsc::channel();
    let (release, release_rx) = mpsc::channel::<()>();
    let (cache, log) = (cache.clone(), Arc::clone(&seen));
    let thread = thread::spawn(move || {
        let lock = DeviceLock::acquire(&cache, key, &mut |e| log.lock().unwrap().push(e)).unwrap();
        acquired_tx.send(()).unwrap();
        release_rx.recv().unwrap();
        drop(lock);
    });
    Waiter {
        seen,
        acquired,
        release,
        thread,
    }
}

impl Waiter {
    fn wait_for_events(&self, count: usize) -> Vec<Event> {
        let start = Instant::now();
        loop {
            let seen = self.seen.lock().unwrap().clone();
            if seen.len() >= count {
                return seen;
            }
            assert!(start.elapsed() < WAIT, "timed out, saw {seen:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_acquired(&self) {
        self.acquired.recv_timeout(WAIT).expect("never acquired");
    }

    fn finish(self) {
        self.release.send(()).unwrap();
        self.thread.join().unwrap();
    }
}

fn queued(position: usize) -> Event {
    Event::Queued { position }
}

#[test]
fn lock_free_device_is_taken_without_queueing() {
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    let mut events = Vec::new();
    let lock = DeviceLock::acquire(&cache, "cpu", &mut |e| events.push(e)).unwrap();
    assert!(events.is_empty());
    drop(lock);
    let queue = cache.locks().join("cpu.queue");
    assert_eq!(fs::read_dir(queue).unwrap().count(), 0);
}

#[test]
fn lock_holders_serialise_and_positions_count_down() {
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    let first = DeviceLock::acquire(&cache, "cuda0", &mut |_| {}).unwrap();

    let second = spawn_waiter(&cache, "cuda0");
    assert_eq!(second.wait_for_events(1), [queued(1)]);
    let third = spawn_waiter(&cache, "cuda0");
    assert_eq!(third.wait_for_events(1), [queued(2)]);
    assert!(second.acquired.try_recv().is_err());

    drop(first);
    second.wait_acquired();
    assert!(third.acquired.try_recv().is_err());
    assert_eq!(third.wait_for_events(2), [queued(2), queued(1)]);

    let second_seen = Arc::clone(&second.seen);
    second.finish();
    third.wait_acquired();
    assert_eq!(second_seen.lock().unwrap().as_slice(), [queued(1)]);
    third.finish();
}

#[test]
fn lock_devices_do_not_block_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    let _cuda = DeviceLock::acquire(&cache, "cuda0", &mut |_| {}).unwrap();
    let mut events = Vec::new();
    let _cpu = DeviceLock::acquire(&cache, "cpu", &mut |e| events.push(e)).unwrap();
    assert!(events.is_empty());
}

#[test]
fn lock_leftover_ticket_without_holder_is_skipped_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    let queue = cache.locks().join("cuda0.queue");
    fs::create_dir_all(&queue).unwrap();
    let stale = queue.join("000000000000000000000001-99999");
    fs::write(&stale, b"").unwrap();

    let mut events = Vec::new();
    let lock = DeviceLock::acquire(&cache, "cuda0", &mut |e| events.push(e)).unwrap();
    assert!(events.is_empty());
    assert!(!stale.exists());
    drop(lock);
}
