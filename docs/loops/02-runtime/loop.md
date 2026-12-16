# Loop 02: Runtime manager
Program: 01-v0-1
Orchestrator: frontier
## Goal
New crate `riff-stem-runtime` gives the layers above one call that turns a model id + device request into a loaded
`riff_stem_engine::Engine`, with zero setup beyond the GPU driver: embedded model registry, verified resumable
download cache, managed ONNX Runtime (via ort `load-dynamic`) + CUDA/cuDNN libs, device detection with the P11
fallback chain, per-device cross-process lock with queue position, VRAM-based batch size, and managed yt-dlp + deno.
Done = `bash scripts/check.sh` passes, and on the Windows RTX desktop an ignored end-to-end test fetches everything
into a temp cache and runs the tiny model on CUDA through `gpu.sh`.

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P2 | Layers: dsp, engine, runtime, core, cli; runtime calls engine, core calls runtime (and uses the `Engine` type runtime re-exports) | see program | |
| P3 | `ort =2.0.0-rc.15`; only `riff-stem-engine` names `ort` | see program | |
| P10 | Managed CUDA: driver only; ORT GPU build + CUDA 13 runtime, cuBLAS, cuFFT, cuDNN 9 fetched on first GPU use, sha256 pinned in the binary, loaded via `load-dynamic`; any failure falls back with the reason; sizes shown before fetching | see program | CUDA toolkit install |
| P11 | `auto`: CUDA > DirectML (Windows) / CoreML (macOS) > CPU. Forced `--device` fails instead of falling back | see program | |
| P15 | Per-device cross-process lock, `queued` event with position; batch size from free memory, `--max-memory` cap | see program | daemon |
| P16 | Embedded `registry/models.toml`, status levels `downloaded` / `params-checked` / `runtime-tested` / `quality-evaluated`; `*.part`, sha256, atomic rename, resume via ranges | see program | |
| P19 | Managed yt-dlp (GPG-verified `SHA2-256SUMS`, key embedded) + deno; update once + retry once, then source error; `--yt-dlp <path>` override; no own download code | see program | own extractor |
| P24 | Edition 2024, `unsafe_code = "forbid"`, `thiserror`; read resolved crate docs first | see program | |
| P25 | `bash scripts/check.sh` before every commit | see program | |
| P26 | `loop/02-runtime` worktree, merge into `dev`, push `dev`; never push `main` | see program | |
| P27 | Cargo feature `managed-tools` (default on): off = yt-dlp/deno only from PATH or `--yt-dlp`, never self-downloaded | see program | |
| P30 | Cache root injectable; tests use temp dirs; network tests `#[ignore]`; no dialogs, no tokens | see program | |
| D1 | HTTP client: `ureq` 3.x (blocking, rustls) | P24 asks L3 to pick; no async runtime needed for sequential downloads | reqwest (pulls tokio) |
| D2 | New crates allowed in this loop, read from resolved docs first: `ureq`, `sha2`, `serde` + `toml` (manifest), `lzma-rust2` + `tar` (pyke `.tar.lzma2` archives), `zip` (NVIDIA wheels, deno zips), `pgp` (rpgp, yt-dlp signature), `tempfile` (dev only). Nothing else without a `decision` log line saying why std or these cannot do it | default; each is implied by P10/P16/P19 and is the mature pure-Rust choice | sequoia (needs nettle), `dirs`, `sysinfo`, `fs4` |
| D3 | Cache root: `RIFF_STEM_CACHE` env, else `%LOCALAPPDATA%\riff-stem` / `$XDG_CACHE_HOME/riff-stem` or `~/.cache/riff-stem` / `~/Library/Caches/riff-stem`, std env only. Every API takes a `Cache` value; nothing reads the env except `Cache::from_env()` | default; P30 injectable; no dep for 10 lines | `dirs` crate |
| D4 | ONNX Runtime library = pyke's ORT 1.31.0 archives, the exact URLs + sha256 from `ort-sys-2.0.0-rc.15/build/download/dist.tsv` (same build family ort is compiled against, P10). Sets: Windows x64 `directml` (CPU + DirectML) and `cuda13,tensorrt,nvrtx,directml` (CUDA); Linux x64 `none` and `cuda13,tensorrt,nvrtx`; macOS arm64 `coreml`. Only the needed files are extracted | default; ABI-matched to ort rc.15 | Microsoft GitHub release zips (CUDA flavour/ABI mismatch risk) |
| D5 | One process loads one ORT library: if the device plan includes CUDA it initialises from the CUDA set (which also has CPU, and DirectML on Windows) so fallback stays in-process; otherwise the base set | default; ORT environment is process-global | reload per device |
| D6 | CUDA libs = NVIDIA PyPI wheels at the versions in `docs/spike.md` (cuda-runtime 13.5.76, cublas 13.11.0.59, cufft 12.5.0.65, cudnn-cu13 9.29.0.40, plus the nvrtc 13.5.79 and nvjitlink 13.5.79 they pulled in), win_amd64 and manylinux x86_64 wheel URLs + sha256 pinned in a Rust table; extract only the `.dll`/`.so*` files; load with `ort::ep::cuda::preload_dylibs` via engine | default; same set the spike passed with | CUDA toolkit |
| D7 | GPU facts from `nvidia-smi` (driver version, "CUDA Version", name, memory.total/free); absent, unparsable or CUDA Version < 13.2 = CUDA unavailable with that reason. No NVML binding | default; ships with every driver, no unsafe/FFI dep | nvml-wrapper |
| D8 | Batch size: CUDA only, `floor((min(free VRAM, max_memory) - 1024 MiB margin) / vram_per_chunk_mib)`, clamped to >= 1. DirectML, CoreML and CPU use batch 1 (free memory there needs FFI or a new dep; CPU gains little from batching). OOM half-batch retry is the pipeline's job (core), not runtime | default; narrower than P15's "VRAM/RAM", logged | sysinfo dep, DXGI FFI |
| D9 | Registry seed: `mel-roformer-vocals` (preset `best`, arch `mel-band-roformer`, stems vocals + instrumental) with fp32 and fp16 files (sizes + sha256 from `docs/spike.md`), chunk params from `docs/spike.md`, `vram_per_chunk_mib` from the spike (fp32 12547, fp16 6435), status `runtime-tested`, licence MIT with the HF card as source. URLs point at `https://huggingface.co/ngtongsheng/riff-stem-models/resolve/main/<file>` (uploaded by the owner in L5; real-download tests stay ignored until then). Other presets come in L5 | default; L1 evidence; L5 owns the zoo | |
| D10 | Lock + queue with std only: `File::lock` (stable since Rust 1.89) on `locks/<device>.lock`; each waiter creates and holds an exclusive lock on `locks/<device>.queue/<seq>-<pid>`; position = live tickets with a lower seq; a ticket whose lock can be taken is stale and removed | default; no pid-liveness API needed | fs4, sysinfo |
| D11 | deno: pinned version + per-platform sha256 in a Rust table (taken from the release's published `.sha256sum` files at execution time). yt-dlp: latest release, verified against `SHA2-256SUMS` + `SHA2-256SUMS.sig` with yt-dlp's embedded public key (`public.key` from the yt-dlp repo, fingerprint recorded in `docs/decisions.md`); update = same verified download, never `yt-dlp -U` | default; deno has no signature; yt-dlp changes weekly so only a signature works | pinned yt-dlp hash |
| D12 | check.sh fetches the ORT base set once for CPU engine tests: `cargo run -q -p riff-stem-runtime --example ort-path` (cache `scratch/cache`, CI caches it) prints the dylib path, check.sh exports `ORT_DYLIB_PATH`. Engine tests init from that path | default; `load-dynamic` has no linked library; keeps CI's tiny CPU test | dropping CPU tests in CI, bash lzma2 extract |
| D13 | Runtime errors expose a `kind()` the CLI maps to exit codes: `Download` (3), `DeviceForced` (4), `Source` (6), `Input` (2). Events go through `&mut dyn FnMut(Event)`: `Download { what, done, total }`, `Queued { position }`, `Fallback { from, to, reason }` | default; L4 maps them to NDJSON and exits (P12) | |
| D14 | CUDA arena strategy `kSameAsRequested` stays hard-coded (debt row stays; one card measured) | default; no new evidence | |
| Preflight | none new: program preflight covers cargo, check.sh, gpu.sh, push dev, worktrees. Runtime downloads are product behaviour, no tokens | | |

## Tasks
| # | Task | Status | Depends | Tier |
|---|---|---|---|---|
| 01 | Runtime crate: cache root + verified resumable download | done | | standard |
| 02 | Model registry + model cache (list, pull, rm) | done | 01 | standard |
| 03 | Managed ORT + CUDA libs, engine `load-dynamic` | done | 01 | frontier |
| 04 | Per-device lock + queue | done | 01 | standard |
| 05 | Device detection, fallback loader, batch size | done | 02, 03, 04 | frontier |
| 06 | Managed yt-dlp + deno | done | 01 | standard |

## Owner actions
- None required. CI stays blocked by Actions billing (program owner action); local `bash scripts/check.sh` is the check.
- Optional after the loop: boot omarchy and run `bash scripts/gpu.sh cargo test -p riff-stem-runtime -- --ignored`
  for the Linux CUDA row.

## Log
<!-- one line per event: YYYY-MM-DD · #NN · result · next -->
2026-12-16 · loop · planned · #01
2026-12-16 · #01 · in-progress · claude-subagent standard
2026-12-16 · #01 · decision · ureq rustls (aws-lc-sys), per-read 30 s stall timeout, Error::NoCacheRoot kind Input, Fallback from/to as String until #03 · subagent deviations, accepted
2026-12-16 · #01 · done · verified acceptance
2026-12-16 · #01 · usage stale · 4 min · tier standard · runner claude-subagent
2026-12-16 · #02 · in-progress · claude-subagent
2026-12-16 · #02 · decision · models::{list,pull,rm,path} free fns over &Cache+&Registry; list/path check size only (hash verified at download); rm removes models/<id>/ · subagent defaults
2026-12-16 · #02 · done · verified acceptance
2026-12-16 · #02 · usage stale · 2 min · tier standard · runner claude-subagent
2026-12-16 · #03 · in-progress · claude-subagent
2026-12-16 · #03 · decision · pyke ORT archives are static-only (ort-sys build/main.rs:183, no onnxruntime.dll), so D4 replaced: managed ORT = Microsoft GitHub v1.31.0 dylib archives (win-x64 CPU, win-x64 gpu_cuda13, linux-x64, linux-x64 gpu_cuda13, osx-arm64) with GitHub API sha256 pinned. No official 1.31 DirectML dylib exists (NuGet/PyPI stop at 1.24.4): DirectML leaves the v0.1 auto chain (P11 becomes CUDA > CoreML > CPU), backlog entry added. D5 unchanged in spirit: CUDA set includes CPU EP. D6 gains nvidia-curand (CUDA 13) on Linux only, needed by ort CUDA_DYLIBS · safe default, reversible; avoids shipping DLLs next to the exe
2026-12-16 · #03 · decision · added flate2 (Microsoft Linux/macOS archives are .tgz; already transitive via zip), lzma-rust2 unused; CudaDirs.preload for nvJitLink/NVRTC; engine real-model CUDA tests moved to runtime tests/managed_cuda.rs, engine DirectML ignored test removed; GPU test cache is fixed %TEMP% dir (ORT holds libs locked) · subagent deviations, accepted
2026-12-16 · #03 · done · verified acceptance
2026-12-16 · #03 · usage stale · 15 min · tier frontier · runner claude-subagent
2026-12-16 · #04 · in-progress · claude-subagent
2026-12-16 · #04 · decision · ticket name = zero-padded unix nanos + pid (arrival order without a counter file); acquire returns Result; tests use threads (OS locks are per handle), no cross-process test · subagent deviations, accepted
2026-12-16 · #04 · done · verified acceptance
2026-12-16 · #04 · usage stale · 2 min · tier standard · runner claude-subagent
2026-12-16 · #06 · in-progress · claude-subagent (before #05, independent)
2026-12-16 · #06 · decision · --yt-dlp path opts out of managed deno too; metadata via --print (no serde_json); yt-dlp size via HEAD; rand 0.8 dev-dep (pgp 0.22 test signing); fake-yt-dlp is a bin target in runtime (examples were stale in cargo test); managed builds only win-x64/linux-x64/macos-arm64 · subagent deviations, accepted
2026-12-16 · #06 · done · verified acceptance
2026-12-16 · #06 · usage stale · 10 min · tier standard · runner claude-subagent
2026-12-16 · #05 · in-progress · claude-subagent
2026-12-16 · #05 · decision · parser reads "CUDA Version" and R620+ "CUDA UMD Version"; CUDA tried only when nvidia-smi says usable; batch from free VRAM read at load start (before lock wait, safe low); CPU also locked; engine init now loads ORT before CUDA libs (fixes panic via system onnxruntime.dll 1.17.1 on a CUDA load error) · subagent deviations + retry 1 fix, accepted
2026-12-16 · #05 · verify fail 1 · plain cargo test panicked: ort fell back to system onnxruntime.dll 1.17.1 · fixed in engine library.rs, retry passed
2026-12-16 · #05 · done · verified acceptance
2026-12-16 · #05 · usage stale · 14 min · tier frontier · runner claude-subagent
2026-12-16 · · vault · C:/Users/PC/vault/sessions/riff-stem/2026-12-16-loop-02-runtime.md
2026-12-16 · · merged to dev
