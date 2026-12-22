# Debt

| What | Why | When to fix |
|---|---|---|
| `Engine::active_device()` proves provider registration (`error_on_failure`), not that every node runs on it | ort 2.0.0-rc.15 has no API that lists the providers a session uses | When ort exposes per-node placement, or if the spike gate shows unexplained CPU time |
| CUDA arena strategy is hard-coded (`kSameAsRequested`) in `riff-stem-engine`, not an `Options` field | Only one model and card measured; no second caller needs another value | L3, when the runtime manages memory per GPU size |
| `--preset fast` on CUDA prints ONNX Runtime `[cudnn_frontend] Error: No execution plans support the graph.` lines to stderr, breaking the NDJSON-only stderr contract | Printed by the native CUDA libraries, outside riff-stem's event writer; not fixed for v0.1 | Before v0.2 |
| `download()` takes no lock, so two first runs can share one `.part` file | sha256 verification catches the corruption and a retry recovers | When concurrent first runs show up as `download` failures |
