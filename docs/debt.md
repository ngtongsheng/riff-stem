# Debt

| What | Why | When to fix |
|---|---|---|
| `Engine::active_device()` proves provider registration (`error_on_failure`), not that every node runs on it | ort 2.0.0-rc.15 has no API that lists the providers a session uses | When ort exposes per-node placement, or if the spike gate shows unexplained CPU time |
| CUDA arena strategy is hard-coded (`kSameAsRequested`) in `sstem-engine`, not an `Options` field | Only one model and card measured; no second caller needs another value | L3, when the runtime manages memory per GPU size |
| `download()` takes no lock, so two first runs can share one `.part` file | sha256 verification catches the corruption and a retry recovers | When concurrent first runs show up as `download` failures |
| The VR converter exports with torch's TorchScript ONNX exporter, which is deprecated | It was the exporter that gave dynamic batch and window axes with torch 2.16.0 | When raising the converter's torch pin |
| Several small v4 VR models peak near 9 GB of VRAM at batch 1; cause untested | Parity passed and batch planning uses the measured figure | When these models run out of memory on smaller cards |
| `best` on CoreML is about as fast as the CPU on an M1 (245 s song: 668-820 s against 999 s; 30 s clip: 126-147 s against 119 s) | Output is correct, and provider options are untuned; cause not investigated | Before promising a Mac speedup for `best` |
| The pinned ffmpeg (BtbN autobuild 2026-11-30) disappears upstream about November 2028 | BtbN keeps month-end builds two years; after that a fresh cache cannot fetch ffmpeg | Move the pin in `tools.rs` before then, at any release |
| Cancelling in the app during a download frees the row, but the download (or a wait for the GPU) goes on in the background and the next run waits for it | `download()`, `DeviceLock::acquire` and the VR conversion take no cancellation token | When users wait on a cancelled download, or when `sstem-runtime` gets cancellation for the CLI |
| Closing the app waits 5 s for the worker, and writing stems cannot be cancelled, so closing in the last seconds of a song of an hour or more could leave a `.part` file (not seen; reasoned from the code) | `write_stems` takes no cancellation token, and D19 limits the wait | With cancellation in `sstem-runtime` and core, or when a left `.part` file is reported |
| The release workflow publishes only after all platforms have built, so a missing macOS runner holds back the Windows files too | `dist` generates `release.yml`, and its release job needs every build job | When a missing runner delays a release by more than a day |
