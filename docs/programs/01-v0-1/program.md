# Program 01: riff-stem v0.1
Merge-lock:
Coordinator: frontier
## Goal
A public, agent-first Rust CLI `riff-stem` that separates a file, a YouTube link or stdin into vocals + instrumental
(Mel-Band Roformer, default) or lead/backing (karaoke preset) with zero setup beyond the GPU driver, fastest on NVIDIA
CUDA (Windows + Linux), working on macOS Apple Silicon. Done = `dev` holds v0.1, `bash scripts/check.sh` passes
on the CI matrix, output matches the PyTorch reference (SNR >= 40 dB), installers and package manifests are ready
for the owner to publish, and `docs/architecture.md` exists.
Architecture explainer for the owner: https://claude.ai/artifact/LCxJfXh5AHZcz1prpyJocu

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P1 | Name `riff-stem` (product name; crates.io availability not checked). Repo `~/work/projects/riff-stem`, `ngtongsheng/riff-stem` (private for now), licence `MIT OR Apache-2.0` | Rust default; "stem" is the search term | karaokefy (kept for a later product), uvr-* |
| P2 | Not a UVR parity port: senior-layered design (AGENTS.md layout): dsp, engine, runtime, core, cli. Each layer only calls the one below | owner goal; uvrstem already ports | single crate, GUI |
| P3 | Inference: `ort` pinned `=2.0.0-rc.15` (ONNX Runtime 1.31). STFT/iSTFT, chunking and overlap-add in Rust outside the ONNX graph. Only `riff-stem-engine` names `ort` | best GPU coverage with least setup; all working Roformer exports drop the in-graph STFT | candle (1.9x slower than PyTorch on CPU in riff-sing, Metal needs macOS 15), tract (CPU only); burn = fallback only if L1 fails |
| P4 | No Python at runtime, ever. Python only in `tools/reference` (uv), dev-time | zero-setup promise | Python sidecar, opt-in plugin |
| P5 | v0.1 presets: `best` = Mel-Band Roformer vocals (Kimberley checkpoint; audiojs/mel-roformer ONNX export is MIT) giving vocals + instrumental; `karaoke` = a Roformer karaoke model (lead vs backing), shipped only with a clear permissive licence, else UVR MDX karaoke ONNX if its licence is clear, else the preset slips to backlog and is logged; `fast` = MDX-Net `UVR-MDX-NET-Voc_FT`, same licence rule. 4-stem, ensembles, de-reverb/de-echo/denoise are backlog | owner scope: vocals/instrumental + karaoke | 4-stem in v0.1 |
| P6 | Default preset is `best` on every device; CPU prints an ETA in progress events | agents get the same output on every machine | auto by device |
| P7 | Precision: GPU defaults to fp16 only if L1 measures SDR loss < 0.1 dB vs fp32 on the eval clips; CPU always fp32; `--precision fp32\|fp16` override | speed and VRAM without audible loss | fp32 always |
| P8 | L1 gate, measured on Windows CUDA: ort fp32 output SNR >= 40 dB vs PyTorch fp32 reference AND ort CUDA wall time for the eval clip <= 1.5x PyTorch CUDA. Fail = program stops (`blocked: needs owner`) with numbers and a recommendation; the owner chooses (burn spike, accept gap). CoreML and Linux numbers are recorded but do not gate | engine choice is the owner's | auto-switch to burn, accept and log |
| P9 | Platforms v0.1: Windows x64 + Linux x64 with NVIDIA CUDA first, macOS arm64 CoreML second, DirectML as the Windows non-NVIDIA fallback, CPU everywhere. Not v0.1: Intel Macs, AMD/Intel GPUs on Linux. Prebuilt ort needs x86-64-v3 CPUs | owner hardware: RTX 5060 Ti 16 GB (sm_120) dual-boot Windows + omarchy, M1 Mac | |
| P10 | Managed CUDA: user needs only the NVIDIA driver. On first GPU use, `riff-stem-runtime` downloads the ONNX Runtime GPU build matching ort's ORT 1.31 plus NVIDIA's redistributable CUDA 13 runtime, cuBLAS and cuDNN 9 libraries (from NVIDIA's redist or PyPI wheels, sha256 pinned in the binary) into the cache and loads them via ort `load-dynamic`. Any failure: fall back to DirectML/CoreML/CPU with the reason in JSON. Versions from L1 (`docs/spike.md`: CUDA >= 13.2, cuDNN >= 9.23 for ort's prebuilt). Record download sizes (est. 1.5-2.5 GB); `doctor` and the `download` event show the size before fetching; sources listed mirror-agnostically so a yanked wheel can be replaced; the GPU `onnxruntime` library must come from the same build family as ort's (pyke or Microsoft release, matched to ORT 1.31 ABI). Needs NVIDIA driver new enough for CUDA 13.2 (`doctor` checks and says so) | zero setup | require CUDA toolkit install |
| P11 | Device fallback chain `auto`: CUDA > DirectML (Windows) / CoreML (macOS) > CPU. `--device` forces one and then fails instead of falling back (exit 4) | predictable for agents | |
| P12 | Agent contract: stdout = exactly one JSON object per run (when stdout is not a TTY, or `--json`), with `schema_version`; progress = NDJSON events on stderr (`queued`, `download`, `progress`, `fallback`, `done`); human text on a TTY. Exit codes: 0 ok, 2 bad input/flags, 3 download failed, 4 device failed with forced `--device`, 5 out of memory after retries, 6 source (yt-dlp) failed. `riff-stem describe` prints the JSON Schema of the contract. JSON contract follows semver independently of the crate | agents parse JSON, not prose | MCP server (backlog), text only |
| P13 | Commands v0.1: `separate <inputs...>` (files, globs, URLs, `-` stdin; `--preset`, `--stems`, `--out`, `--format wav\|flac`, `--device`, `--precision`, `--force`), `models list\|pull\|rm` (shows status levels P16), `doctor` (driver, GPU, VRAM, disk, cache, what will be used), `describe`, `cache dir\|clear`. Batch inputs reuse one loaded model | complete agent surface, nothing more | |
| P14 | Idempotent outputs: skip work when the output stems exist and their sidecar key (input content hash + model id + options) matches; `"cached": true` in JSON; `--force` reruns. Output names `<out>/<input-stem>.<stem>.<ext>` | agents retry calls | |
| P15 | Resources: cross-process file lock per device so concurrent invocations queue (`queued` event with position), no OOM. Chunk batch size from free VRAM/RAM, `--max-memory` override, OOM retries with half batch before exit 5. CPU decode/STFT of chunk N+1 is pipelined with GPU inference of chunk N | several agents call at once; keep the GPU busy | daemon (backlog), no coordination |
| P16 | Model registry (borrowed from uvrstem): embedded manifest `registry/models.toml` with id, arch, preset, stems, chunk params, url, size, sha256, licence, source, and a status level: `downloaded` / `params-checked` / `runtime-tested` / `quality-evaluated`. Downloads to `*.part`, verify sha256, atomic rename, resume when the server supports ranges | honest status, provenance | "ready" flag |
| P17 | Models: own ONNX export pipeline in `tools/reference` (fp32 + fp16, opset >= 17, STFT removed, verified vs PyTorch), published to Hugging Face `ngtongsheng/riff-stem-models` by the owner (`hf upload`). Only explicitly permissive weights. Third-party exports may be used as a reference only | licence control, karaoke needs own export | third-party hosts only, user converts |
| P18 | Audio I/O without ffmpeg: `symphonia` (all features) decode, `rubato` resample to 44.1 kHz, write WAV (`hound`) and FLAC (pure-Rust encoder; if none passes a round-trip test, FLAC moves to backlog, logged). Opus/exotic input: use `ffmpeg` only if already on PATH, else exit 2 with a clear message | small, pure Rust | managed ffmpeg, MP3 output (backlog) |
| P19 | YouTube: any URL input goes through a managed `yt-dlp` standalone binary + `deno` (its JS runtime), downloaded from their GitHub releases on first URL use and verified against the published `SHA2-256SUMS` whose GPG signature (`SHA2-256SUMS.sig`, yt-dlp's public key embedded in the binary) is checked; the self-update is verified the same way; cached with the models. yt-dlp streams best audio to stdout into the decoder. On a 403/extraction failure: update yt-dlp once, retry once, then exit 6. `--yt-dlp <path>` override. JSON adds `source.url`, `source.title`, `source.duration`; outputs named from the title. riff-stem contains no download code of its own; README says so | owner wants link input with zero setup; yt-dlp breaks weekly | own extractor, rustypipe (403s in riff-sing), PATH-only |
| P20 | Library API for riff-sing: `riff-stem-core` exposes `separate(input: &Path, out_dir: &Path, opts, progress: &mut dyn FnMut(f64), cancel: &CancellationToken) -> Result<Stems>` (same shape as riff-sing `StemSeparator` in `crates/media/src/import/separator.rs`) plus a PCM-buffer variant. The riff-sing migration itself is backlog | migration becomes one adapter file | |
| P21 | Quality evidence: L1 uses MUSDB18 7 s preview clips (free download via the `musdb` package, local `scratch/` only) concatenated into one eval clip with ground-truth stems; L5 evaluates every shipped model on MUSDB18-HQ test set (owner downloads ~23 GB into `scratch/musdb18hq`) and records SDR in the registry (`quality-evaluated`). CI uses synthetic signals only | comparable to leaderboards; research licence stays local | own multitracks |
| P22 | Development machine: owner's Windows RTX desktop (git-bash). Planning on the Mac; `/run-program` runs on Windows. Linux CUDA checked by the owner booting omarchy at loop ends (not gating); macOS CoreML checked on the Mac in L6 | GPU local, Windows is the hardest platform | Mac + SSH |
| P23 | VRAM: every GPU command runs through `bash scripts/gpu.sh <cmd...>` (L1 #01): stops `llama-server.exe` and `basalt.exe`, runs the command, restarts the AI stack with `C:\Users\PC\Projects\ai-setup\scripts\bootstrap.bat` in a trap even on failure, then runs `health-check.bat`. No-op wrapper on non-Windows | local AI stack holds 11-15 GB of 16 GB | leave it running |
| P24 | Workspace conventions: Rust stable via rustup (toolchain file), edition 2024, `unsafe_code = "forbid"`, `thiserror` in libraries, `anyhow` in the CLI, async only where needed (downloads: blocking `reqwest` or `ureq` is acceptable; pick one in L3 and log). Version-sensitive crates: read the resolved version's docs first | quality bar | |
| P25 | Checks for every task: `bash scripts/check.sh` (fmt, clippy `-D warnings`, test). CI: GitHub Actions on `dev` pushes and PRs, matrix ubuntu-latest, windows-latest, macos-14 (CPU only) | local equals CI | |
| P26 | Git: loops on `loop/NN-slug` worktrees, merge into `dev`, push `dev`. Never push `main`; owner fast-forwards it and tags releases | global deny rule on pushing main | allow rule for main |
| P27 | Release (L6): `dist` (cargo-dist) builds GitHub release archives + shell and PowerShell installers for x86_64 Linux, x86_64 Windows, aarch64 macOS; Homebrew tap formula, AUR `riff-stem-bin` PKGBUILD, winget and scoop manifests are generated into `packaging/`; owner publishes each, plus `cargo publish`. Package-manager builds (Homebrew, AUR, winget, scoop) declare yt-dlp/deno as dependencies and disable self-download of executables (cargo feature `managed-tools`, on by default for release archives and `cargo install`) | owner picked all four channels | |
| P28 | Upscaling (AudioSR) is a later program behind its own spike (diffusion speed, ONNX export, licence). Not designed for now | different pipeline, slow | v0.1 |
| P29 | Backlog of everything after v0.1 lives in `docs/backlog.md`; loops append newly found initiatives there, never build them | owner asked for a backlog | |
| P30 | Unattended safety: no test or check opens an OS dialog, prompts, needs a token or touches the real user cache dir (cache root is injectable; tests use temp dirs). Network-dependent tests are ignored by default and run with `--ignored` | runs without the owner | |
| P31 | Executors for this program never run on the local AI stack (no local/free runners): `gpu.sh` stops it | an executor would kill its own model | |
| P32 | Batch runs: JSON has a top-level `status` (`ok`, `partial`, `failed`) and a per-input `results` array (each with its own status, stems or error code); exit 0 only when all succeed, exit 7 for partial failure, otherwise the first failure's code | agents need per-file outcomes | |
| P33 | DirectML leaves v0.1 (revises P9, P11): `auto` = CUDA > CoreML (macOS) > CPU. Windows non-NVIDIA GPUs run on CPU in v0.1; DirectML is `docs/backlog.md` item 8 | L3 #03: Microsoft ships no ORT 1.31 DirectML dylib and pyke archives are static-only; the NuGet 1.24.4 DirectML set cannot share a process with the CUDA set (L3 D5). Owner hardware is NVIDIA. Reversible: owner can reopen it | Separate DirectML process or a second ORT build in v0.1 |
| P34 | v0.1 ships two presets: `best` (Mel-Roformer vocals) and `fast` (KUIELab MDX-Net A vocals, MIT). `karaoke` and BS-Roformer slip on licence (P5 rule), `docs/backlog.md` items 10-11 | L5 #01 licence audit: no karaoke or BS-Roformer checkpoint has a permissive weights licence from its author | Ship without clear licence |
| Preflight | Allow rules committed in `.claude/settings.json` (cargo, rustup, uv, check.sh, gpu.sh, push dev, worktrees; deny push main). Public repo created and `dev` pushed during planning. Owner actions: Windows toolchain before L1; HF upload (L5); MUSDB18-HQ download (L5); publish to crates.io, AUR, Homebrew tap, winget, scoop (L6); omarchy Linux checks at loop ends; Mac CoreML check (L6). No agent handles a token | tokens never touch agents | |

## Loops
| Loop | Scope | Depends | File areas | Status | Est. tasks by tier | Actual | Path |
|---|---|---|---|---|---|---|---|
| L1 | Spike + workspace: Cargo workspace, CI, `scripts/check.sh` + `gpu.sh`, PyTorch reference + goldens, Mel-Roformer ONNX export, Rust STFT + chunk overlap-add, ort engine (CUDA, DirectML, CPU; CoreML compiled, measured in L6), benchmark + gate report | | `Cargo.toml`, `rust-toolchain.toml`, `scripts/`, `.github/`, `tools/`, `fixtures/`, `crates/riff-stem-dsp/`, `crates/riff-stem-engine/`, `docs/spike.md` | done | s3 f3 | s3 f3 · usage unknown (stale) · 141 min | docs/loops/01-spike |
| L2 | Separation library: decode (symphonia), resample (rubato), WAV/FLAC write, `separate()` API (P20) with progress + cancel, Roformer and MDX-Net chunk schemes, pipelined CPU/GPU batches | L1 | `crates/riff-stem-core/`, `crates/riff-stem-dsp/` (MDX additions), `fixtures/golden/{core,mdx}/`, `tools/reference/` (scratch env, MDX reference), `crates/riff-stem-runtime/src/registry.rs`, `crates/riff-stem-engine/src/error.rs` | done | s3 f1 | s5 f2 · usage unknown (stale) · 74 min | docs/loops/03-core |
| L3 | Runtime manager: registry manifest + status levels, verified download cache with resume, managed ORT-GPU + CUDA/cuDNN libs, managed yt-dlp + deno with update-and-retry, device detection + fallback chain, per-device lock + queue, memory-based batch sizing | L1 | `crates/riff-stem-runtime/`, `registry/`, `crates/riff-stem-engine/` (load-dynamic wiring) | done | s3 f2 | s4 f2 · usage unknown (stale) · 48 min | docs/loops/02-runtime |
| L4 | Agent CLI: commands P13, JSON contract + `describe` schema, NDJSON progress, exit codes, idempotent outputs, URL/stdin input, agent skill file `skills/riff-stem/SKILL.md` + README agent section | L2 L3 | `crates/riff-stem/`, `skills/`, `README.md` | done | s4 f1 | s5 f1 · usage unknown (stale) · 27 min | docs/loops/04-cli |
| L5 | Model zoo: export + verify BS-Roformer (if licence allows), karaoke model, MDX Voc_FT; licence check per model; SDR on MUSDB18-HQ; fp16 variants; registry entries; HF upload prepared (owner runs) | L3 | `tools/reference/`, `registry/`, `docs/models.md` | partial: #08 #09 (owner) | s3 f1 | | docs/loops/05-model-zoo |
| L6 | Release: `dist` config, installers, CI release workflow, packaging manifests (Homebrew, AUR, winget, scoop), README, `docs/architecture.md`, smoke-test checklist (Windows, omarchy, Mac CoreML) | L4 L5 | `dist-workspace.toml`, `.github/workflows/release.yml`, `packaging/`, `README.md`, `docs/` | outlined | e2 s2 | | |

## Cost stats
| Tier | Samples | Avg 5h % | Avg 7d % | Min samples | Avg min |
|---|---|---|---|---|---|
| economy | 0 | | | 0 | |
| standard | 0 | | | 17 | 9.0 |
| frontier | 0 | | | 8 | 17.1 |

## Owner actions
- Before L1, on Windows, once (about 20 minutes; git-bash or PowerShell):
  0. Update the NVIDIA driver to the latest Game Ready/Studio release. Check: `nvidia-smi` shows "CUDA Version: 13.2" or higher (CUDA 13.2 needs a recent R580+ driver)
  1. `winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` (accept the admin prompt)
  2. `winget install --id Rustlang.Rustup`, then `rustup default stable`
  3. `winget install --id astral-sh.uv` and `winget install --id Gyan.FFmpeg` (musdb needs ffmpeg/ffprobe)
  4. `gh auth login` (HTTPS, so git can push `dev`), if not already signed in on Windows
  5. `node ~/work/bin/sync.mjs`; then if `~/work/projects/riff-stem` exists run `git -C ~/work/projects/riff-stem pull`, else `git clone https://github.com/ngtongsheng/riff-stem ~/work/projects/riff-stem`
  6. Open a new terminal in `~/work/projects/riff-stem` (so PATH has the new tools) and start `/run-program docs/programs/01-v0-1/program.md`. `scripts/gpu.sh` does not exist yet: L1 task 01 creates it and checks that the AI stack comes back
- CI does not run: GitHub Actions billing/spending limit blocks workflows on this repo (seen at L1 merge). Fix in GitHub Settings > Billing > Spending limits (or make the repo public), then re-run the latest `dev` workflow: `gh run rerun --repo ngtongsheng/riff-stem $(gh run list --repo ngtongsheng/riff-stem --branch dev -L1 --json databaseId -q ".[0].databaseId")`. Not gating; local `bash scripts/check.sh` is the check until then.
- End of L1 (optional, not gating): boot omarchy, `bash scripts/spike-run.sh linux` in the repo, commit `docs/spike.md` changes.
- L5 #08 (blocks L5 merge, ~35 min): download MUSDB18-HQ (https://zenodo.org/records/3338373, `musdb18hq.zip`, ~23 GB) and unzip so `C:/Users/PC/projects/riff-stem/scratch/musdb18hq/test/` holds 50 track folders (`ls scratch/musdb18hq/test | wc -l` = 50).
- L5 #09 (blocks L5 merge, ~10 min): review `scratch/hf-upload/README.md` (KUIELab MIT LICENSE carries an AIcrowd copyright line; authors also publish onnx_A.zip as CC-BY-4.0: confirm MIT redistribution is fine), then in the repo `uvx --from huggingface_hub hf auth login` and `uvx --from huggingface_hub hf upload ngtongsheng/riff-stem-models "C:/Users/PC/projects/riff-stem/scratch/hf-upload" . --repo-type model` (1.4 GB).
- L6: run `bash scripts/spike-run.sh macos` on the Mac for the CoreML row (models come from Hugging Face by then).
- L6: `cargo publish` per crate in the order L6 lists; publish Homebrew tap, AUR, winget, scoop from `packaging/`; run `docs/smoke-test.md` on Windows, omarchy and the Mac; fast-forward and tag `main`.

## Log
<!-- one line per event: YYYY-MM-DD · <loop id> · result · next -->
2026-12-13 · program · planned · L1 docs/loops/01-spike
2026-12-16 · program · coordinator moved to Windows desktop (P22); repo cloned to ~/projects/riff-stem; owner toolchain present (driver 621.40 CUDA 13.5, rustup 1.29.3/rustc 1.100.1, uv, ffmpeg, MSVC 14.44); ~/.cargo/bin not on herdr PATH, executor told to prepend it
2026-12-16 · L1 · slots 1 · pace · usage stale
2026-12-16 · L1 · running · sub-w1p1-loop-01 (w1:t2)
2026-12-16 · L1 · merge lock granted · gate P8 pass (SNR 47.88 dB, 0.83x PyTorch); fp16 GPU default (P7)
2026-12-16 · L1 · done · 6/6 merged to dev 38b8f34; gate P8 pass; lock cleared; tab w1:t2 closed; cost stats: minutes only (usage stale); CI blocked by Actions billing (owner action) · schedule L3 (critical path) then L2
2026-12-16 · L3 · planned · docs/loops/02-runtime
2026-12-16 · L3 · planned · docs/loops/02-runtime
2026-12-16 · L3 · slots 1 · pace · usage stale
2026-12-16 · L3 · running · sub-w1p1-loop-02 (w1:t4)
2026-12-16 · L3 · merge lock granted · 6/6 verified
2026-12-16 · L3 · done · 6/6 merged to dev 716acb5; CUDA e2e pass; DirectML dropped from v0.1 (P33, owner may reopen); lock cleared; tab w1:t4 closed; cost stats minutes only (usage stale) · plan L2
2026-12-16 · L2 · planned · docs/loops/03-core (L5's MDX Voc_FT entry needs L2 #05 per-arch registry schema; shared scratch via RIFF_STEM_SCRATCH = main checkout scratch, D1)
2026-12-16 · L2 · planned · docs/loops/03-core
2026-12-16 · L2 · slots 1 · pace · usage stale
2026-12-16 · L2 · running · sub-w1p1-loop-03 (w1:t5)
2026-12-16 · L2 · merge lock granted · 7/7 verified
2026-12-16 · L2 · done · 7/7 merged to dev becc202; parity and speed bars pass; lock cleared; cost stats minutes only (usage stale) · plan L4 (tie with L5 on dependents, lower id)
2026-12-16 · L4 · planned · docs/loops/04-cli
2026-12-16 · L4 · planned · docs/loops/04-cli
2026-12-16 · L4 · slots 1 · pace · usage stale
2026-12-16 · L4 · running · sub-w1p1-loop-04 (w1:t6)
2026-12-16 · L4 · merge lock granted · 6/6, CUDA fp16 run 7.34 s, cached rerun 0.02 s
2026-12-16 · L4 · done · 6/6 merged to dev defd71b; CUDA run + cached rerun pass; lock cleared; tab w1:t6 closed; cost stats minutes only (usage stale) · plan L5 (scratch/musdb18hq not present yet)
2026-12-16 · L5 · planned · docs/loops/05-model-zoo (9 tasks e1 s7 f1; #08 parks on owner MUSDB18-HQ, #09 on owner hf upload; #01-#07 run first)
2026-12-16 · L5 · planned · docs/loops/05-model-zoo (#08 waits on MUSDB18-HQ, #09 on HF upload)
2026-12-16 · L5 · slots 1 · pace · usage stale
2026-12-16 · L5 · running · sub-w1p1-loop-05 (w1:t7)
2026-12-16 · L5 · partial: #08 #09 (owner) · #01-07 done, karaoke + BS-Roformer slipped on licence (P34); branch loop/05-model-zoo 65dd961, worktree kept · L6 waits on L5
2026-12-16 · vault · sessions/riff-stem/2026-12-16-program-01-v0-1.md · program parked: L5 partial on owner, L6 waits
