# Program 01: stemsplit v0.1
Merge-lock:
Coordinator: frontier
## Goal
A public, agent-first Rust CLI `stemsplit` that separates a file, a YouTube link or stdin into vocals + instrumental
(Mel-Band Roformer, default) or lead/backing (karaoke preset) with zero setup beyond the GPU driver, fastest on NVIDIA
CUDA (Windows + Linux), working on macOS Apple Silicon. Done = `dev` holds v0.1, `bash scripts/check.sh` passes
on the CI matrix, output matches the PyTorch reference (SNR >= 40 dB), installers and package manifests are ready
for the owner to publish, and `docs/architecture.md` exists.
Architecture explainer for the owner: https://claude.ai/artifact/LCxJfXh5AHZcz1prpyJocu

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P1 | Name `stemsplit` (free on crates.io and GitHub 2026-12-13). Repo `~/work/projects/stemsplit`, public `ngtongsheng/stemsplit`, licence `MIT OR Apache-2.0` | Rust default; "stem" is the search term | karaokefy (kept for a later product), uvr-* |
| P2 | Not a UVR parity port: senior-layered design (AGENTS.md layout): dsp, engine, runtime, core, cli. Each layer only calls the one below | owner goal; uvrstem already ports | single crate, GUI |
| P3 | Inference: `ort` pinned `=2.0.0-rc.15` (ONNX Runtime 1.31). STFT/iSTFT, chunking and overlap-add in Rust outside the ONNX graph. Only `stemsplit-engine` names `ort` | best GPU coverage with least setup; all working Roformer exports drop the in-graph STFT | candle (1.9x slower than PyTorch on CPU in singray-rs, Metal needs macOS 15), tract (CPU only); burn = fallback only if L1 fails |
| P4 | No Python at runtime, ever. Python only in `tools/reference` (uv), dev-time | zero-setup promise | Python sidecar, opt-in plugin |
| P5 | v0.1 presets: `best` = Mel-Band Roformer vocals (Kimberley checkpoint; audiojs/mel-roformer ONNX export is MIT) giving vocals + instrumental; `karaoke` = a Roformer karaoke model (lead vs backing), shipped only with a clear permissive licence, else UVR MDX karaoke ONNX if its licence is clear, else the preset slips to backlog and is logged; `fast` = MDX-Net `UVR-MDX-NET-Voc_FT`, same licence rule. 4-stem, ensembles, de-reverb/de-echo/denoise are backlog | owner scope: vocals/instrumental + karaoke | 4-stem in v0.1 |
| P6 | Default preset is `best` on every device; CPU prints an ETA in progress events | agents get the same output on every machine | auto by device |
| P7 | Precision: GPU defaults to fp16 only if L1 measures SDR loss < 0.1 dB vs fp32 on the eval clips; CPU always fp32; `--precision fp32\|fp16` override | speed and VRAM without audible loss | fp32 always |
| P8 | L1 gate, measured on Windows CUDA: ort fp32 output SNR >= 40 dB vs PyTorch fp32 reference AND ort CUDA wall time for the eval clip <= 1.5x PyTorch CUDA. Fail = program stops (`blocked: needs owner`) with numbers and a recommendation; the owner chooses (burn spike, accept gap). CoreML and Linux numbers are recorded but do not gate | engine choice is the owner's | auto-switch to burn, accept and log |
| P9 | Platforms v0.1: Windows x64 + Linux x64 with NVIDIA CUDA first, macOS arm64 CoreML second, DirectML as the Windows non-NVIDIA fallback, CPU everywhere. Not v0.1: Intel Macs, AMD/Intel GPUs on Linux. Prebuilt ort needs x86-64-v3 CPUs | owner hardware: RTX 5060 Ti 16 GB (sm_120) dual-boot Windows + omarchy, M1 Mac | |
| P10 | Managed CUDA: user needs only the NVIDIA driver. On first GPU use, `stemsplit-runtime` downloads the ONNX Runtime GPU build matching ort's ORT 1.31 plus NVIDIA's redistributable CUDA 13 runtime, cuBLAS and cuDNN 9 libraries (from NVIDIA's redist or PyPI wheels, sha256 pinned in the binary) into the cache and loads them via ort `load-dynamic`. Any failure: fall back to DirectML/CoreML/CPU with the reason in JSON | zero setup | require CUDA toolkit install |
| P11 | Device fallback chain `auto`: CUDA > DirectML (Windows) / CoreML (macOS) > CPU. `--device` forces one and then fails instead of falling back (exit 4) | predictable for agents | |
| P12 | Agent contract: stdout = exactly one JSON object per run (when stdout is not a TTY, or `--json`), with `schema_version`; progress = NDJSON events on stderr (`queued`, `download`, `progress`, `fallback`, `done`); human text on a TTY. Exit codes: 0 ok, 2 bad input/flags, 3 download failed, 4 device failed with forced `--device`, 5 out of memory after retries, 6 source (yt-dlp) failed. `stemsplit describe` prints the JSON Schema of the contract. JSON contract follows semver independently of the crate | agents parse JSON, not prose | MCP server (backlog), text only |
| P13 | Commands v0.1: `separate <inputs...>` (files, globs, URLs, `-` stdin; `--preset`, `--stems`, `--out`, `--format wav\|flac`, `--device`, `--precision`, `--force`), `models list\|pull\|rm` (shows status levels P16), `doctor` (driver, GPU, VRAM, disk, cache, what will be used), `describe`, `cache dir\|clear`. Batch inputs reuse one loaded model | complete agent surface, nothing more | |
| P14 | Idempotent outputs: skip work when the output stems exist and their sidecar key (input content hash + model id + options) matches; `"cached": true` in JSON; `--force` reruns. Output names `<out>/<input-stem>.<stem>.<ext>` | agents retry calls | |
| P15 | Resources: cross-process file lock per device so concurrent invocations queue (`queued` event with position), no OOM. Chunk batch size from free VRAM/RAM, `--max-memory` override, OOM retries with half batch before exit 5. CPU decode/STFT of chunk N+1 is pipelined with GPU inference of chunk N | several agents call at once; keep the GPU busy | daemon (backlog), no coordination |
| P16 | Model registry (borrowed from uvrstem): embedded manifest `registry/models.toml` with id, arch, preset, stems, chunk params, url, size, sha256, licence, source, and a status level: `downloaded` / `params-checked` / `runtime-tested` / `quality-evaluated`. Downloads to `*.part`, verify sha256, atomic rename, resume when the server supports ranges | honest status, provenance | "ready" flag |
| P17 | Models: own ONNX export pipeline in `tools/reference` (fp32 + fp16, opset >= 17, STFT removed, verified vs PyTorch), published to Hugging Face `ngtongsheng/stemsplit-models` by the owner (`hf upload`). Only explicitly permissive weights. Third-party exports may be used as a reference only | licence control, karaoke needs own export | third-party hosts only, user converts |
| P18 | Audio I/O without ffmpeg: `symphonia` (all features) decode, `rubato` resample to 44.1 kHz, write WAV (`hound`) and FLAC (pure-Rust encoder; if none passes a round-trip test, FLAC moves to backlog, logged). Opus/exotic input: use `ffmpeg` only if already on PATH, else exit 2 with a clear message | small, pure Rust | managed ffmpeg, MP3 output (backlog) |
| P19 | YouTube: any URL input goes through a managed `yt-dlp` standalone binary + `deno` (its JS runtime), downloaded from their GitHub releases on first URL use and verified against published SHA-256 sums, cached with the models. yt-dlp streams best audio to stdout into the decoder. On a 403/extraction failure: update yt-dlp once, retry once, then exit 6. `--yt-dlp <path>` override. JSON adds `source.url`, `source.title`, `source.duration`; outputs named from the title. stemsplit contains no download code of its own; README says so | owner wants link input with zero setup; yt-dlp breaks weekly | own extractor, rustypipe (403s in singray-rs), PATH-only |
| P20 | Library API for singray-rs: `stemsplit-core` exposes `separate(input: &Path, out_dir: &Path, opts, progress: &mut dyn FnMut(f64), cancel: &CancellationToken) -> Result<Stems>` (same shape as singray-rs `StemSeparator` in `crates/media/src/import/separator.rs`) plus a PCM-buffer variant. The singray migration itself is backlog | migration becomes one adapter file | |
| P21 | Quality evidence: L1 uses MUSDB18 7 s preview clips (free download via the `musdb` package, local `scratch/` only) concatenated into one eval clip with ground-truth stems; L5 evaluates every shipped model on MUSDB18-HQ test set (owner downloads ~23 GB into `scratch/musdb18hq`) and records SDR in the registry (`quality-evaluated`). CI uses synthetic signals only | comparable to leaderboards; research licence stays local | own multitracks |
| P22 | Development machine: owner's Windows RTX desktop (git-bash). Planning on the Mac; `/run-program` runs on Windows. Linux CUDA checked by the owner booting omarchy at loop ends (not gating); macOS CoreML checked on the Mac in L6 | GPU local, Windows is the hardest platform | Mac + SSH |
| P23 | VRAM: every GPU command runs through `bash scripts/gpu.sh <cmd...>` (L1 #01): stops `llama-server.exe` and `basalt.exe`, runs the command, restarts the AI stack with `C:\Users\PC\Projects\ai-setup\scripts\bootstrap.bat` in a trap even on failure, then runs `health-check.bat`. No-op wrapper on non-Windows | local AI stack holds 11-15 GB of 16 GB | leave it running |
| P24 | Workspace conventions: Rust stable via rustup (toolchain file), edition 2024, `unsafe_code = "forbid"`, `thiserror` in libraries, `anyhow` in the CLI, async only where needed (downloads: blocking `reqwest` or `ureq` is acceptable; pick one in L3 and log). Version-sensitive crates: read the resolved version's docs first | quality bar | |
| P25 | Checks for every task: `bash scripts/check.sh` (fmt, clippy `-D warnings`, test). CI: GitHub Actions on `dev` pushes and PRs, matrix ubuntu-latest, windows-latest, macos-14 (CPU only) | local equals CI | |
| P26 | Git: loops on `loop/NN-slug` worktrees, merge into `dev`, push `dev`. Never push `main`; owner fast-forwards it and tags releases | global deny rule on pushing main | allow rule for main |
| P27 | Release (L6): `dist` (cargo-dist) builds GitHub release archives + shell and PowerShell installers for x86_64 Linux, x86_64 Windows, aarch64 macOS; Homebrew tap formula, AUR `stemsplit-bin` PKGBUILD, winget and scoop manifests are generated into `packaging/`; owner publishes each, plus `cargo publish` | owner picked all four channels | |
| P28 | Upscaling (AudioSR) is a later program behind its own spike (diffusion speed, ONNX export, licence). Not designed for now | different pipeline, slow | v0.1 |
| P29 | Backlog of everything after v0.1 lives in `docs/backlog.md`; loops append newly found initiatives there, never build them | owner asked for a backlog | |
| P30 | Unattended safety: no test or check opens an OS dialog, prompts, needs a token or touches the real user cache dir (cache root is injectable; tests use temp dirs). Network-dependent tests are ignored by default and run with `--ignored` | runs without the owner | |
| Preflight | Allow rules committed in `.claude/settings.json` (cargo, rustup, uv, check.sh, gpu.sh, push dev, worktrees; deny push main). Public repo created and `dev` pushed during planning. Owner actions: Windows toolchain before L1; HF upload (L5); MUSDB18-HQ download (L5); publish to crates.io, AUR, Homebrew tap, winget, scoop (L6); omarchy Linux checks at loop ends; Mac CoreML check (L6). No agent handles a token | tokens never touch agents | |

## Loops
| Loop | Scope | Depends | File areas | Status | Est. tasks by tier | Actual | Path |
|---|---|---|---|---|---|---|---|
| L1 | Spike + workspace: Cargo workspace, CI, `scripts/check.sh` + `gpu.sh`, PyTorch reference + goldens, Mel-Roformer ONNX export, Rust STFT + chunk overlap-add, ort engine (CUDA, DirectML, CoreML, CPU), benchmark + gate report | | `Cargo.toml`, `rust-toolchain.toml`, `scripts/`, `.github/`, `tools/`, `fixtures/`, `crates/stemsplit-dsp/`, `crates/stemsplit-engine/`, `docs/spike.md` | planned | s3 f3 | | docs/loops/01-spike |
| L2 | Separation library: decode (symphonia), resample (rubato), WAV/FLAC write, `separate()` API (P20) with progress + cancel, Roformer and MDX-Net chunk schemes, pipelined CPU/GPU batches | L1 | `crates/stemsplit-core/`, `crates/stemsplit-dsp/` (MDX additions), `fixtures/golden/core/` | outlined | s3 f1 | | |
| L3 | Runtime manager: registry manifest + status levels, verified download cache with resume, managed ORT-GPU + CUDA/cuDNN libs, managed yt-dlp + deno with update-and-retry, device detection + fallback chain, per-device lock + queue, memory-based batch sizing | L1 | `crates/stemsplit-runtime/`, `registry/`, `crates/stemsplit-engine/` (load-dynamic wiring) | outlined | s3 f2 | | |
| L4 | Agent CLI: commands P13, JSON contract + `describe` schema, NDJSON progress, exit codes, idempotent outputs, URL/stdin input, agent skill file `skills/stemsplit/SKILL.md` + README agent section | L2 L3 | `crates/stemsplit/`, `skills/`, `README.md` | outlined | s4 f1 | | |
| L5 | Model zoo: export + verify BS-Roformer (if licence allows), karaoke model, MDX Voc_FT; licence check per model; SDR on MUSDB18-HQ; fp16 variants; registry entries; HF upload prepared (owner runs) | L3 | `tools/reference/`, `registry/`, `docs/models.md` | outlined | s3 f1 | | |
| L6 | Release: `dist` config, installers, CI release workflow, packaging manifests (Homebrew, AUR, winget, scoop), README, `docs/architecture.md`, smoke-test checklist (Windows, omarchy, Mac CoreML) | L4 L5 | `dist-workspace.toml`, `.github/workflows/release.yml`, `packaging/`, `README.md`, `docs/` | outlined | e2 s2 | | |

## Cost stats
| Tier | Samples | Avg 5h % | Avg 7d % | Min samples | Avg min |
|---|---|---|---|---|---|
| economy | 0 | | | 0 | |
| standard | 0 | | | 0 | |
| frontier | 0 | | | 0 | |

## Owner actions
- Before L1, on Windows (git-bash or PowerShell), once:
  1. `winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` (accept the admin prompt)
  2. `winget install --id Rustlang.Rustup` then `rustup default stable`
  3. `winget install --id astral-sh.uv`
  4. `node ~/work/bin/sync.mjs`, then `git clone https://github.com/ngtongsheng/stemsplit ~/work/projects/stemsplit` and start `/run-program docs/programs/01-v0-1/program.md` in that folder
- End of L1 (optional, not gating): boot omarchy, `bash scripts/spike-run.sh linux` in the repo, commit `docs/spike.md` changes.
- L5: download MUSDB18-HQ (https://zenodo.org/records/3338373, ~23 GB) and unzip into `scratch/musdb18hq` on Windows.
- L5: `hf auth login` then the `hf upload` command L5 writes into `docs/models.md`.
- L6: `cargo publish` per crate in the order L6 lists; publish Homebrew tap, AUR, winget, scoop from `packaging/`; run `docs/smoke-test.md` on Windows, omarchy and the Mac; fast-forward and tag `main`.

## Log
<!-- one line per event: YYYY-MM-DD · <loop id> · result · next -->
2026-12-13 · program · planned · L1 docs/loops/01-spike
