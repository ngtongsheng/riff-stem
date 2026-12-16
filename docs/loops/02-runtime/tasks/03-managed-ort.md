---
tier: frontier
why: switches ort linking to load-dynamic across engine, tests, check.sh and CI on three OSes; DLL search order and archive formats are easy to get wrong
depends: [01]
---
# 03 Managed ORT + CUDA libs, engine `load-dynamic`
## Goal
`riff-stem-engine` uses ort `load-dynamic` with an explicit `init(ort_dylib, cuda_dirs)`; `riff-stem-runtime` fetches,
verifies and extracts the right pyke ORT 1.31.0 set (D4, D5) and the NVIDIA CUDA wheels (D6) into the cache and
returns their paths; `check.sh` keeps the tiny CPU engine test running (D12); the DLL-copy debt is gone.
## Context
- Start with `bash scripts/gpu.sh --restore`. Decisions P3, P10, D2, D4, D5, D6, D12 in `docs/loops/02-runtime/loop.md`.
- ort source (resolved version): `~/.cargo/registry/src/index.crates.io-*/ort-2.0.0-rc.15/` — features in
  `Cargo.toml` (`load-dynamic` = std + preload-dylibs + ort-sys/disable-linking), `ort::init_from(path)` in
  `src/environment.rs`, `ep::cuda::preload_dylibs(cuda_root, cudnn_root)` in `src/ep/cuda.rs`, `ORT_DYLIB_PATH` in
  `src/lib.rs`. Archive URLs + sha256: `ort-sys-2.0.0-rc.15/build/download/dist.tsv`; archive format (tar inside raw
  LZMA2, dict 64 MiB) in `ort-sys-2.0.0-rc.15/build/download/extract.rs`. Use default-features = false on ort and
  re-add what the engine needs (std, ndarray, api-31, cuda/directml/coreml per target) — check against the docs.
- CUDA wheels: versions in `docs/spike.md` "CUDA libraries (D7)". Get win_amd64 and manylinux x86_64 wheel URLs and
  sha256 from PyPI's JSON API (`https://pypi.org/pypi/<name>/<version>/json`), pin them in a Rust table with sizes.
  Windows DLLs live under `nvidia/cu13/bin/x86_64` and `nvidia/cudnn/bin` in the wheels; check the Linux layout.
- Engine stays the only crate naming `ort`: runtime passes paths into `riff_stem_engine::init(...)`; runtime
  re-exports `Engine`, `Device`, `Options` for core.
- Report total download sizes per set (needed by `doctor` and the `download` event, P10): expose
  `plan(device_set) -> Vec<(what, bytes)>`. Record measured sizes in `docs/decisions.md`.
- Current debt rows in `docs/debt.md`: DLL copy beside test exe (remove the code and the row when gone).
## Files to touch
- `crates/riff-stem-engine/Cargo.toml`, `src/session.rs`, `src/lib.rs`, `tests/tiny.rs`
- `crates/riff-stem-runtime/src/ort_lib.rs`, `src/cuda.rs`, `src/lib.rs`, `Cargo.toml`, `examples/ort-path.rs`
- `scripts/check.sh`, `.github/workflows/ci.yml` (cache `scratch/cache`), `tools/spike` (keep it building: init from `ORT_DYLIB_PATH`)
- `docs/debt.md`, `docs/decisions.md`
## Steps
1. Engine: `load-dynamic`, `pub fn init(ort_dylib: &Path, cuda: Option<CudaDirs>) -> Result<()>` (idempotent; second
   call with a different path = error), `Engine::load` errors clearly if `init` was not called.
2. Runtime `ort_lib::ensure(cache, set, events) -> PathBuf` (download via task 01, extract only the ORT dylibs and
   provider libs, atomic dir rename); `cuda::ensure(cache, events) -> CudaDirs`.
3. `examples/ort-path.rs` + check.sh exporting `ORT_DYLIB_PATH` (D12); engine tests init from it.
4. Ignored test (network + GPU): temp cache, ensure CUDA set + CUDA libs, init, load `fixtures/onnx/tiny.onnx` on
   CUDA, run, `active_device() == Cuda`. Ignored test for the real fp16 model from `scratch/models/` if present.
## Acceptance
- `bash scripts/check.sh` passes (first run downloads the base set into `scratch/cache`).
- `bash scripts/gpu.sh cargo test -p riff-stem-runtime -- --ignored` passes on the Windows desktop, with
  `scratch/cuda-libs` NOT on PATH for the test (prove the managed libs are used: rename `scratch/cuda-libs` aside for
  the run, restore after).
- `bash scripts/gpu.sh cargo test -p riff-stem-engine -- --ignored` still passes.
- No test executable needs DLLs copied next to it; debt row removed.
## Out of scope
- Choosing the device and fallback (task 05). Driver checks (task 05). TensorRT.
