---
tier: standard
why: thin wrapper over ort, but execution providers, CUDA DLL loading and the pinned RC API need care
depends: [03]
---
# 05 riff-stem-engine: ort sessions + providers
## Goal
`riff-stem-engine` loads an ONNX model with a chosen execution provider (CUDA, DirectML, CoreML, CPU), reports
which one is actually active, and runs a batch of fixed-shape fp32 tensors.
## Context
- Decisions P3, P11, D5, D7, D10. Start with `bash scripts/gpu.sh --restore`.
- Step 0: check rc.15's prebuilt binary list (ort docs `prebuilt-binaries`, `ort-sys` dist list) for a Windows set
  with both CUDA and DirectML. If they don't combine, make `directml` a separate cargo feature of the engine and
  build the spike twice; log it in `docs/decisions.md`.
- Set CUDA EP `use_tf32 = 0` by default (D4); expose it as an option. IO contract in `docs/spike.md` (task 03). Tiny model `fixtures/onnx/tiny.onnx`.
- `ort = "=2.0.0-rc.15"`; read its docs for that exact version (docs.rs and
  https://github.com/pykeio/ort/tree/main/docs/content: execution-providers, prebuilt-binaries). Features per target:
  `cuda` + `directml` on Windows, `cuda` on Linux, `coreml` on macOS (target-specific dependencies). Keep
  `download-binaries` for now; L3 switches to `load-dynamic`.
- CUDA DLLs for the spike come from `scratch/cuda-libs` (D7): find NVIDIA's CUDA 13 runtime, cuBLAS and cuDNN 9
  PyPI wheels (`uv pip index versions` / pypi.org), install exact versions (CUDA >= 13.2, cuDNN >= 9.23)
  into `scratch/cuda-libs` with `uv venv` + `uv pip install`, record names, versions and sizes in `docs/spike.md`.
  `gpu.sh` puts them on PATH; never prefix commands with `PATH=`.
- Provider registration can silently fall back to CPU: detect that (ort's registration result / session
  provider list) and surface it.
## Files to touch
- `crates/riff-stem-engine/Cargo.toml`, `src/lib.rs`, `src/session.rs`, `src/device.rs`, `src/error.rs`
- `crates/riff-stem-engine/tests/tiny.rs`
- `docs/spike.md` (CUDA libs section)
## Steps
1. `Device` enum (Cuda, DirectMl, CoreMl, Cpu) and `Engine::load(path, device, opts) -> Result<Engine>` with
   `active_device()`; error type says why a provider failed.
2. `Engine::run(batch: ArrayView4<f32>) -> Result<Array4<f32>>` (or the rank task 03 recorded).
3. Test with the tiny model on CPU (CI); a `#[ignore]` test loads the real fp32 model from `scratch/models/` on CUDA.
## Acceptance
- `cargo test -p riff-stem-engine` passes on all three CI OS (CPU).
- `bash scripts/gpu.sh cargo test -p riff-stem-engine -- --ignored` passes on Windows and asserts
  `active_device() == Cuda` (a silent CPU fallback fails the test).
- `bash scripts/check.sh` passes.
## Out of scope
- Managed downloads and `load-dynamic` (L3), batching policy, the separation pipeline.
