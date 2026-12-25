# sstem
Splits songs into stems, such as vocals and instrumental, on your own computer.

<!-- template:start -->
## Shared rules
This block comes from `project-template`. Change it there; edits here are overwritten or block updates.

- Checks: `bash scripts/check.sh` before every commit. CI runs the same script.
- Dependencies: `bash scripts/audit.sh` looks for known security problems. It needs the network; run it before a release.
- Scripts start as `bash scripts/<name>.sh`; the executable bit is not reliable on Windows.
- Command line: a repo with `docs/cli-rules.md` follows it for output, exit codes, errors and folders.
- App: a repo with `docs/app-standard.md` follows it for parts, props, tokens, gallery and pictures; its own look is in `docs/design.md`.
- Branches: work lands on the GitHub default branch. Where that is `dev`, `main` moves only at a release.
- Release: steps and the manual list are in `docs/release.md`.
- Structure: read `docs/architecture.md` before a change that touches more than one part; update it in the same change.
- Decisions: `docs/decisions.md`, newest last. `## YYYY-MM-DD · Title`, then what was decided, then `Why:`. Optional lines:
  `Rejected:` and `Replaced by:`. Never delete an old entry; add `Replaced by:`.
- Shortcuts: one row in the table of `docs/debt.md`.
- Secrets: never commit them. The hook in `.githooks` scans staged files; turn it on once per clone with
  `git config core.hooksPath .githooks`.
<!-- template:end -->

Agent-first Rust CLI that splits songs into stems (vocals, instrumental). Install, pass a file, a YouTube link or
stdin, get stems back. The tool manages models, GPU libraries, yt-dlp and memory itself. Open source,
`MIT OR Apache-2.0`, repository `github.com/ngtongsheng/sstem`.

Design: `docs/architecture.md`. Behaviour decisions: `docs/decisions.md`. Backlog: `docs/backlog.md`.
Shortcuts: `docs/debt.md`.
Read `docs/design.md` before any change in `app/`; how the app is built is in `docs/architecture.md` (Desktop app).

## Layout
| Path | Crate | Holds |
|---|---|---|
| `crates/sstem-dsp` | `sstem-dsp` | STFT/iSTFT, windows, chunking and overlap-add, VR band split and merge. Pure Rust, no I/O |
| `crates/sstem-engine` | `sstem-engine` | ONNX Runtime (`ort`) sessions, execution-provider choice. Only crate that names `ort` |
| `crates/sstem-runtime` | `sstem-runtime` | model registry, verified download cache, managed CUDA libs, managed yt-dlp, deno and uv, VR converter (`converter/`), GPU lock |
| `crates/sstem-core` | `sstem-core` | `separate()` pipeline, decode/resample/encode, presets. The library other apps import |
| `crates/sstem-batch` | `sstem-batch` | one input at a time through one loaded model: URL fetch, sidecars, `settings.json`. Shared by the CLI and the app |
| `crates/sstem` | `sstem` | the CLI binary: commands, JSON contract, exit codes |
| `app` | `stem-app` | the Windows desktop app "Stem": React and Vite in `src/`, Tauri in `src-tauri/`, its own Cargo workspace and lockfile |
| `tools/reference` | (Python, uv) | dev-only PyTorch reference, golden recorder, ONNX export. Never shipped |
| `tools/catalog` | (Python, uv) | dev-only UVR snapshot generator and model verification. Never shipped |
| `tools/upscale` | (Python, uv) | dev-only spike: Apollo for "restore lossy audio", LSD and ONNX error gates, codec comparison. Never shipped |

Calls only go to lower layers (`docs/architecture.md`). Libraries use `thiserror`; the CLI uses `anyhow`.

## Checks
- `bash scripts/check.sh` before every commit: `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. CI runs it on Linux, Windows, macOS.
- On Windows it ends with `bash scripts/check-app.sh`, locally and in CI: `cargo fmt`, clippy and tests in
  `app/src-tauri`, and Biome, typecheck, tests and build in `app/`.
  Run the app with `pnpm --dir app tauri dev` (Vite on port 5273); build its exe with `pnpm --dir app tauri build --no-bundle`, and the
  per-user NSIS installer (unsigned, `app/src-tauri/target/release/bundle/nsis/`) with `pnpm --dir app tauri build`.
  The `Release` workflow builds that installer too, on pull requests as well (`.github/workflows/build-app.yml`).
  Parts: `pnpm --dir app gallery`. Screens on a mocked backend: `/preview.html?board=<name>` there, boards in
  `app/src/preview/boards.ts`.
  `pnpm --dir app screenshots [folder] [board...]` writes the docs pictures from them with headless Edge, into
  `docs/images/` unless a folder is given.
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

## Development machines
- Primary: Windows with an NVIDIA GPU (RTX 5060 Ti 16 GB), git-bash shell. Linux CUDA is checked on Arch, macOS CoreML
  on an Apple silicon Mac.
- The maintainer's Windows machine also runs a local AI model server that holds most of the VRAM. Every command that
  uses the GPU runs through `bash scripts/gpu.sh <command...>`: it stops the model server if one is running, runs the
  command, and restarts the stack with `bootstrap.bat` even when the command fails. Never call `taskkill` or
  `bootstrap.bat` directly. Start every GPU task with `bash scripts/gpu.sh --restore` (a killed shell skips traps).
  A coding agent served by that model server must not run GPU commands: `gpu.sh` would stop its own model. On other
  platforms `gpu.sh` only runs the command.
- Run Python from the repo root as `uv run --project tools/reference python tools/reference/<script>.py`.
- Debugging ort linking: `cargo build -vv` (the global deny on `**/build/**` hides `target/*/build/*/output`).
- Never spawn long-running or visible-window processes from a tool terminal. Bounded commands only.

## Models and licences
- Only weights with an explicit permissive licence are published to `ngtongsheng/riff-stem-models` on Hugging Face.
  Record licence and source per model in the registry.
- Never bundle or re-host weights with an unclear licence. UVR catalog entries download from UVR's release and show
  licence `unknown`.
- Python runs on a user's machine only to convert a VR checkpoint to ONNX, once per model: the locked converter in
  `crates/sstem-runtime/converter/` under a pinned uv, inside the cache (L9 P12). Separation itself is Rust and ONNX.
  All other Python (`tools/reference`, `tools/catalog`) is dev-only.

## Branches
- Work on a branch in a worktree, merge into `dev`, push `dev`.
- `main` moves only in a release task, by a fast-forward from `dev` (`docs/release.md`), never by force.
- Never publish to crates.io, Hugging Face, AUR, Homebrew, winget or scoop; only the maintainer does that.