# Debt

| What | Why | When to fix |
|---|---|---|
| `Engine::active_device()` proves provider registration (`error_on_failure`), not that every node runs on it | ort 2.0.0-rc.15 has no API that lists the providers a session uses | When ort exposes per-node placement, or if the spike gate shows unexplained CPU time |
| CUDA arena strategy is hard-coded (`kSameAsRequested`) in `sstem-engine`, not an `Options` field | Only one model and card measured; no second caller needs another value | L3, when the runtime manages memory per GPU size |
| `--preset fast` on CUDA prints ONNX Runtime `[cudnn_frontend] Error: No execution plans support the graph.` lines to stderr, breaking the NDJSON-only stderr contract | Printed by the native CUDA libraries, outside sstem's event writer; not fixed for v0.1 | Before v0.2 |
| `download()` takes no lock, so two first runs can share one `.part` file | sha256 verification catches the corruption and a retry recovers | When concurrent first runs show up as `download` failures |
| Release archives ship no LGPL/GPL licence text for the statically linked LAME; only a README notice with links | Loop 7 added MP3 output; release packaging was out of scope | Before the next release with MP3 (add a third-party notices file in `dist-workspace.toml`) |
| The VR converter exports with torch's TorchScript ONNX exporter, which is deprecated | It was the exporter that gave dynamic batch and window axes with torch 2.16.0 | When raising the converter's torch pin |
| Several small v4 VR models peak near 9 GB of VRAM at batch 1; cause untested | Parity passed and batch planning uses the measured figure | When these models run out of memory on smaller cards |
| `best` on CoreML is about as fast as the CPU on an M1 (245 s song: 668-820 s against 999 s; 30 s clip: 126-147 s against 119 s) | Output is correct, and provider options are untuned; cause not investigated | Before promising a Mac speedup for `best` |
| The pinned ffmpeg (BtbN autobuild 2026-11-30) disappears upstream about November 2028 | BtbN keeps month-end builds two years; after that a fresh cache cannot fetch ffmpeg | Move the pin in `tools.rs` before then, at any release |
