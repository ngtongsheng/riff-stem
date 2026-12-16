# Debt

| What | Why | When to fix |
|---|---|---|
| `Engine::active_device()` proves provider registration (`error_on_failure`), not that every node runs on it | ort 2.0.0-rc.15 has no API that lists the providers a session uses | When ort exposes per-node placement, or if the spike gate shows unexplained CPU time |
| CUDA arena strategy is hard-coded (`kSameAsRequested`) in `riff-stem-engine`, not an `Options` field | Only one model and card measured; no second caller needs another value | L3, when the runtime manages memory per GPU size |
| `tools/spike` re-implements peak normalisation, SNR/SDR and WAV I/O in one `main.rs`; `riff-stem-core` now owns that pipeline | The owner's `spike-run.sh linux/macos` rows still run the spike as is (L2 D12) | Delete `tools/spike` after L6's Mac row |
