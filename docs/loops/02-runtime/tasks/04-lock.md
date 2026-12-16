---
tier: standard
why: small but concurrency-sensitive; design fixed in D10, tests prove it
depends: [01]
---
# 04 Per-device lock + queue
## Goal
`DeviceLock::acquire(cache, device_key, events) -> DeviceLock` blocks until the calling process holds the device,
emitting `Queued { position }` whenever its position changes; drop releases. Stale tickets from killed processes
never block anyone.
## Context
- Decisions P15, D10, D13 in `docs/loops/02-runtime/loop.md`. `std::fs::File::lock` / `try_lock` (stable since
  Rust 1.89; the toolchain is 1.100) — read the std docs for semantics on Windows vs Unix.
- `device_key` is a plain string (e.g. `cuda0`, `directml0`, `cpu`) so this task does not depend on the engine.
- Polling interval for position updates ~200 ms; no busy loop.
## Files to touch
- `crates/riff-stem-runtime/src/lock.rs`, `src/lib.rs`
- `crates/riff-stem-runtime/tests/lock.rs`
## Steps
1. Ticket file per waiter (sequence from a counter file updated under its own short lock, or creation-ordered name;
   pick one and comment why), exclusive lock held on the ticket while waiting and running.
2. Position = live tickets with a lower sequence; a ticket that `try_lock` succeeds on is stale: remove it.
3. Acquire the device lock file; remove own ticket on drop.
4. Tests: two holders in threads serialise; a third reports position 2 then 1; a leftover ticket file with no
   holder is skipped. If threads cannot model separate processes on one OS (lock semantics per handle), spawn the
   test binary itself as a child process.
## Acceptance
- `cargo test -p riff-stem-runtime lock` passes, repeatable (`for i in 1 2 3 4 5; do cargo test -p riff-stem-runtime lock || break; done`).
- `bash scripts/check.sh` passes.
## Out of scope
- Choosing the device (task 05), GPU memory accounting across processes.
