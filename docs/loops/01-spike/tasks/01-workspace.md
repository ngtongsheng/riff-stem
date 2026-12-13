---
tier: standard
why: boilerplate plus one wrapper script with Windows process handling that must never leave the AI stack down
depends: []
---
# 01 Workspace, CI, check.sh, gpu.sh
## Goal
A Cargo workspace that builds and passes `bash scripts/check.sh` on Windows (git-bash), Linux and macOS, CI running
the same script, and `scripts/gpu.sh` that frees the GPU for one command and always restores the local AI stack.
## Context
- Read `AGENTS.md` (layout, checks, dev machine) and program decisions P23-P26, P30.
- Owner installed rustup, MSVC Build Tools and uv (program Owner actions). Verify with `rustc -V`, `cargo -V`, `uv -V`;
  if missing, mark this task `blocked: owner toolchain` and stop.
- Local AI stack (Windows only): processes `llama-server.exe` and `basalt.exe`; restart with
  `C:\Users\PC\Projects\ai-setup\scripts\bootstrap.bat` (windowless), check with `...\scripts\health-check.bat`.
  In git-bash use `taskkill //f //im llama-server.exe` and `taskkill //f //t //im basalt.exe` (ignore "not found").
## Files to touch
- `Cargo.toml` (workspace: members `crates/*`, `tools/spike` later; `[workspace.package]` edition 2024,
  license `MIT OR Apache-2.0`, repository URL; `[workspace.lints.rust] unsafe_code = "forbid"`;
  `[workspace.lints.clippy]` all = warn), `rust-toolchain.toml` (stable, components rustfmt + clippy),
  `rustfmt.toml`
- `crates/riff-stem-dsp/` (empty lib crate with `lints.workspace = true`, so the workspace builds)
- `scripts/check.sh`, `scripts/gpu.sh`
- `.github/workflows/ci.yml`
- `docs/debt.md`, `docs/decisions.md` (headers only)
## Steps
1. Workspace files and the empty `riff-stem-dsp` crate. Build once to create `Cargo.lock` (commit it).
2. `scripts/check.sh`: `set -euo pipefail`, cd to repo root, add `~/.cargo/bin` to PATH if cargo is missing,
   run fmt check, clippy `--workspace --all-targets -- -D warnings`, `cargo test --workspace`.
3. `scripts/gpu.sh <cmd...>` and `scripts/gpu.sh --restore`. On Windows (`uname` matches MINGW/MSYS):
   - Lock with refcount: `mkdir scratch/gpu.lock` holds a `count` file; nested or parallel calls increment it; only
     the first call stops the stack and only the last one out restarts it.
   - Before stopping, record which server runs in `scratch/gpu.lock/stack`: `basalt.exe` running = `qwen4`;
     `llama-server.exe` whose command line (PowerShell `Get-CimInstance Win32_Process`) contains `qwen` = `qwen`;
     other llama-server = default; nothing running = `none` (then never restart it).
   - Restart = `cmd //c` `bootstrap.bat` with the recorded argument (none for default), bounded by `timeout 120`,
     then `health-check.bat` bounded by `timeout 60`.
   - `trap` the restart on EXIT INT TERM HUP. Exit with the command's status.
   - `--restore`: if `scratch/gpu.lock` exists and no riff-stem GPU command is running (its PID file is stale),
     restart the recorded stack and remove the lock. Idempotent; safe to run at the start of every task (D10).
   - Add every `bin`/`lib` dir under `scratch/cuda-libs` to PATH when present (D7).
   - Elsewhere: no stopping or restarting; still set LD_LIBRARY_PATH from `scratch/cuda-libs` on Linux, then
     `exec "$@"`.
   - Print one stderr line when stopping and restarting. Never leave the stack down.
4. CI: on push to `dev` and PRs; matrix `ubuntu-latest`, `windows-latest`, `macos-14`; rustup toolchain from the
   toolchain file; cache `~/.cargo` and `target`; run `bash scripts/check.sh`.
5. Commit on the loop branch; the executor merges into `dev` and pushes `dev` (P26).
## Acceptance
- `bash scripts/check.sh` exits 0 locally.
- `bash scripts/gpu.sh nvidia-smi` on Windows: prints the GPU table, then `tasklist | grep -i -E "llama-server|basalt"`
  shows the stack running again within 60 s (or `health-check.bat` reports healthy).
- `bash scripts/gpu.sh false` exits 1 and the stack is still restarted.
- Nested: `bash scripts/gpu.sh bash scripts/gpu.sh nvidia-smi` stops and restarts the stack exactly once.
- Kill test: start `bash scripts/gpu.sh sleep 600` in the background, `kill -9` its PID, then `bash scripts/gpu.sh
  --restore` brings the stack back and removes the lock.
- `nvidia-smi` shows "CUDA Version" >= 13.2; if lower, mark `blocked: owner driver update` (program Owner actions 0).
- After pushing `dev`, `gh run list --branch dev --limit 1` shows the CI run green on all three OS.
## Notes
- Debugging ort/linker problems: the global deny on `**/build/**` hides `target/*/build/*/output`; use
  `cargo build -vv` instead of reading those files.
## Out of scope
- Any other crate, Python, release tooling.
