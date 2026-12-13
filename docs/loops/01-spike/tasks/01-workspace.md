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
- `crates/stemsplit-dsp/` (empty lib crate with `lints.workspace = true`, so the workspace builds)
- `scripts/check.sh`, `scripts/gpu.sh`
- `.github/workflows/ci.yml`
- `docs/debt.md`, `docs/decisions.md` (headers only)
## Steps
1. Workspace files and the empty `stemsplit-dsp` crate. Build once to create `Cargo.lock` (commit it).
2. `scripts/check.sh`: `set -euo pipefail`, cd to repo root, add `~/.cargo/bin` to PATH if cargo is missing,
   run fmt check, clippy `--workspace --all-targets -- -D warnings`, `cargo test --workspace`.
3. `scripts/gpu.sh <cmd...>`: on Windows (`uname` matches MINGW/MSYS) stop both processes, `trap` an EXIT handler
   that runs `cmd //c <bootstrap.bat path>` then `health-check.bat`, run the command, exit with its status.
   Elsewhere just `exec "$@"`. Print one stderr line when stopping and restarting. Never leave the stack down.
4. CI: on push to `dev` and PRs; matrix `ubuntu-latest`, `windows-latest`, `macos-14`; rustup toolchain from the
   toolchain file; cache `~/.cargo` and `target`; run `bash scripts/check.sh`.
5. Commit on the loop branch; the executor merges into `dev` and pushes `dev` (P26).
## Acceptance
- `bash scripts/check.sh` exits 0 locally.
- `bash scripts/gpu.sh nvidia-smi` on Windows: prints the GPU table, then `tasklist | grep -i -E "llama-server|basalt"`
  shows the stack running again within 60 s (or `health-check.bat` reports healthy).
- `bash scripts/gpu.sh false` exits 1 and the stack is still restarted.
- After pushing `dev`, `gh run list --branch dev --limit 1` shows the CI run green on all three OS.
## Out of scope
- Any other crate, Python, release tooling.
