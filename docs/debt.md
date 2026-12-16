# Debt

| What | Why | When to fix |
|---|---|---|
| `riff-stem-engine` GPU tests copy `onnxruntime_providers_*.dll` and `DirectML.dll` next to the test executable | Cargo 1.100 puts test binaries under `target/debug/build/.../out/`, where ort's `copy-dylibs` does not reach | L3, when the managed runtime switches ort to `load-dynamic` |
| `Engine::active_device()` proves provider registration (`error_on_failure`), not that every node runs on it | ort 2.0.0-rc.15 has no API that lists the providers a session uses | When ort exposes per-node placement, or if the spike gate shows unexplained CPU time |
| CUDA arena strategy is hard-coded (`kSameAsRequested`) in `riff-stem-engine`, not an `Options` field | Only one model and card measured; no second caller needs another value | L3, when the runtime manages memory per GPU size |
| `tools/spike` re-implements peak normalisation, SNR/SDR and WAV I/O in one `main.rs` | Throwaway benchmark; L2 builds real I/O and normalisation in `riff-stem-core` | L2: move normalisation and I/O into core, keep the spike or delete it |
