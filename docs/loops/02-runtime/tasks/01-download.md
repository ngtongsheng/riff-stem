---
tier: standard
why: new crate plus HTTP resume, hashing and atomic rename; well-known patterns, but correctness is tested
depends: []
---
# 01 Runtime crate: cache root + verified resumable download
## Goal
`crates/riff-stem-runtime` exists with a `Cache` (injectable root, D3), the runtime `Error` with `kind()` and the
`Event` callback type (D13), and `download(url, dest, sha256, size, what, events)` that writes `*.part`, resumes
with HTTP Range when the server supports it, verifies sha256, and renames atomically.
## Context
- Start with `bash scripts/gpu.sh --restore`. Prefix `PATH="$HOME/.cargo/bin:$PATH"` if `cargo` is missing.
- Decisions P16, P24, P30, D1, D2, D3, D13 in `docs/loops/02-runtime/loop.md`. Layout and rules: `AGENTS.md`.
- `ureq` 3.x (read docs for the resolved version: body reader, headers, rustls default). `sha2` for hashing.
- Wrong hash: delete the `.part`, error kind `Download`. A server ignoring Range (200 instead of 206): restart from 0.
- Progress events at most every ~1 MiB or 250 ms, plus a final one.
## Files to touch
- `crates/riff-stem-runtime/Cargo.toml`, `src/lib.rs`, `src/cache.rs`, `src/download.rs`, `src/error.rs`, `src/event.rs`
- `crates/riff-stem-runtime/tests/download.rs`
- `AGENTS.md` layout row only if wording changes (crate already listed)
## Steps
1. Crate skeleton (workspace lints, `publish = false` like the engine for now), depends on `riff-stem-engine` only from task 03 on.
2. `Cache::new(root)`, `Cache::from_env()`, subdir helpers (`models/`, `ort/`, `cuda/`, `tools/`, `locks/`).
3. `download()` as in Goal; returns the final path; already-present file with matching hash = no network.
4. Tests against a tiny std `TcpListener` HTTP server in the test file (no new dep): full download, resume from a
   partial `.part` (206), server without Range (200 restart), hash mismatch removes `.part`, existing valid file skips.
## Acceptance
- `cargo test -p riff-stem-runtime` passes (no network).
- `bash scripts/check.sh` passes.
## Out of scope
- Registry, ORT, CUDA, yt-dlp, locks (later tasks). Parallel or mirrored downloads.
