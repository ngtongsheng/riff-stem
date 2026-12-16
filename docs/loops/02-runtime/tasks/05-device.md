---
tier: frontier
why: the public entry point core uses; fallback chain, forced-device errors, D5 library choice and batch math must fit together
depends: [02, 03, 04]
---
# 05 Device detection, fallback loader, batch size
## Goal
`runtime::load(cache, model_id, precision, DeviceRequest, max_memory, events) -> Loaded { engine, device, batch,
lock, fallbacks }`: detects GPUs (D7), plans the chain (P11), ensures the libraries (task 03, one ORT set per D5),
pulls the model (task 02), takes the device lock (task 04), tries each device and emits `Fallback` with the reason
on failure; a forced device fails with kind `DeviceForced`. Also `runtime::probe(cache) -> Probe` (driver, GPU,
VRAM, CUDA version, what `auto` would pick, bytes still to download) for `doctor` in L4.
## Context
- Decisions P6, P7, P10, P11, P15, D5, D7, D8, D13 in `docs/loops/02-runtime/loop.md`.
- Precision default: fp16 on CUDA/DirectML/CoreML, fp32 on CPU (P7 and `docs/decisions.md`); explicit precision wins.
  If the model lacks the requested precision file, error kind `Input`.
- nvidia-smi parsing is a pure function over captured text: unit-test with fixture strings (header with
  "CUDA Version: 13.5", missing binary, old driver 12.x, multi-GPU, garbage). Use `--query-gpu=name,driver_version,
  memory.total,memory.free --format=csv,noheader,nounits` plus the plain header for the CUDA version.
- Batch per D8 is a pure function: unit-test edges (free < one chunk = 1, max_memory cap, margin).
- Fallback test without a GPU: inject a failing step (e.g. a CUDA set path that does not exist) and assert the
  `Fallback` event and that CPU loads the tiny model; forced CUDA with the same failure returns `DeviceForced`.
- The lock must be held before the model loads on the device and stays in `Loaded` until dropped.
## Files to touch
- `crates/riff-stem-runtime/src/gpu.rs` (nvidia-smi), `src/plan.rs` (chain + batch), `src/load.rs`, `src/lib.rs`
- `crates/riff-stem-runtime/tests/load.rs`
- `docs/decisions.md` (minimum driver evidence)
## Steps
1. `gpu.rs`: run + parse nvidia-smi; CUDA usable iff present and CUDA Version >= 13.2 (P10), else a reason string.
2. `plan.rs`: chain for `auto` per OS, single entry for forced; batch fn.
3. `load.rs`: D5 library choice, ensure libs, init engine once, lock, load, fallback loop; `probe()`.
4. Ignored end-to-end test on the RTX desktop: temp cache, `auto` picks CUDA, tiny model runs, batch > 1 for the
   fp16 registry entry when free VRAM allows (AI stack stopped by gpu.sh).
## Acceptance
- `cargo test -p riff-stem-runtime` passes on CPU (no GPU, no network).
- `bash scripts/gpu.sh cargo test -p riff-stem-runtime -- --ignored` passes on the Windows desktop.
- `bash scripts/check.sh` passes.
## Out of scope
- OOM half-batch retry (core/L2), CLI flags and JSON (L4), DirectML/CoreML free-memory queries (D8).
