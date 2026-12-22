# riff-stem

Agent-first Rust CLI that splits songs into stems (vocals, instrumental, karaoke). Install, pass a file, a YouTube
link or stdin, get stems back. The tool manages models, GPU libraries, yt-dlp and memory itself. Open source,
`MIT OR Apache-2.0`. Private repo `ngtongsheng/riff-stem`.

Plan: `~/friday/docs/8-riff-stem/programs/1-v0-1/program.md` (decisions P1-P32).
Loops: `~/friday/docs/8-riff-stem/loops/`. Backlog: `docs/backlog.md`.
Shortcuts: `docs/debt.md`. Behaviour decisions made during loops: `docs/decisions.md`.

## Layout (target; crates are created by the loop that first needs them)
| Path | Crate | Holds |
|---|---|---|
| `crates/riff-stem-dsp` | `riff-stem-dsp` | STFT/iSTFT, windows, chunking and overlap-add. Pure Rust, no I/O |
| `crates/riff-stem-engine` | `riff-stem-engine` | ONNX Runtime (`ort`) sessions, execution-provider choice. Only crate that names `ort` |
| `crates/riff-stem-runtime` | `riff-stem-runtime` | model registry, verified download cache, managed CUDA libs, managed yt-dlp + deno, GPU lock |
| `crates/riff-stem-core` | `riff-stem-core` | `separate()` pipeline, decode/resample/encode, presets. The library other apps import |
| `crates/riff-stem` | `riff-stem` | the CLI binary: commands, JSON contract, exit codes |
| `tools/reference` | (Python, uv) | dev-only PyTorch reference, golden recorder, ONNX export. Never shipped |
| `tools/spike` | `riff-stem-spike` (unpublished) | Loop 1 benchmark binary |

Each layer only calls the one below it. Libraries use `thiserror`; the CLI uses `anyhow`.

## Checks
- `bash scripts/check.sh` before every commit: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. CI runs it on Linux, Windows, macOS.
- `unsafe` is forbidden workspace-wide. Fix lint causes; never silence lints to pass.
- Version-sensitive crates (`ort`, `symphonia`, `rubato`, `realfft`, `clap`): read the resolved version's docs
  (docs.rs or `cargo doc`) before use. `ort` is pinned to `=2.0.0-rc.15`.
- Test DSP, parsers, transforms, registry/download logic, exit codes and the JSON contract. Skip glue.

## Golden tests
- `tools/reference` records PyTorch outputs. Rust must match: end-to-end audio SNR >= 40 dB against the reference;
  pure DSP with identical maths >= 90 dB.
- Small goldens (synthetic signals, scaled-down parameters, < 300 KB total) are committed in `fixtures/golden/` and
  run in CI.
- Model weights, real audio and large tensors live only in gitignored `scratch/`; tests that need them print a
  skip note and pass when the files are absent.
- Never hand-edit golden files; re-record them.

## Development machine
- Primary: owner's Windows desktop with an RTX 5060 Ti 16 GB (git-bash shell). Linux CUDA is checked on the same
  machine booted into omarchy (Arch); macOS CoreML on the owner's M1 Mac.
- The Windows desktop runs a local AI model server that holds 11-15 GB of VRAM. Every command that uses the GPU runs
  through `bash scripts/gpu.sh <command...>`: it stops the model server, runs the command, and restarts the stack
  with `bootstrap.bat` even when the command fails. Never call `taskkill` or `bootstrap.bat` directly. Start every
  task with `bash scripts/gpu.sh --restore` (a killed shell skips traps). Executors never run on the local AI stack.
- Run Python from the repo root as `uv run --project tools/reference python tools/reference/<script>.py`.
- Debugging ort linking: `cargo build -vv` (the global deny on `**/build/**` hides `target/*/build/*/output`).
- Never spawn long-running or visible-window processes from a tool terminal. Bounded commands only.

## Models and licences
- Only weights with an explicit permissive licence are published to `ngtongsheng/riff-stem-models` on Hugging Face.
  Record licence and source per model in the registry. Unclear licence = not shipped.
- No Python at runtime, ever. Python exists only under `tools/reference`.

## Branches
- Each loop works on `<project-id>/<loop-id>` in a worktree, merges into `dev`, pushes `dev`.
- Never push `main`; the owner fast-forwards it for releases.
- Never publish to crates.io, Hugging Face, AUR, Homebrew, winget or scoop; those are owner actions.
