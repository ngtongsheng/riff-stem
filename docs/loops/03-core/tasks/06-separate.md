---
tier: frontier
why: the central pipeline: threads, OOM retry, cancel, two schemes and the public API riff-sing and the CLI build on
depends: [03, 04, 05]
---
# 06 core separation pipeline + P20 API
## Goal
`riff-stem-core` separates audio end to end: `Separator::load` once, then `separate_file` / `separate_pcm` /
`write_stems` per input, and the P20 free fn `separate()`. STFT, model and iSTFT run as a 3-stage pipeline; OOM
halves the batch; progress and cancel work.
## Context
- Decisions P15, P20, D5, D6, D8, D9, D10, D11, D12 in `docs/loops/03-core/loop.md`.
- Runtime entry: `riff_stem_runtime::{Host, load, Loaded, Cache, DeviceRequest, Precision, Registry, Event}`
  (`crates/riff-stem-runtime/src/load.rs`). `Loaded.batch` is the starting batch; `Loaded` holds the device lock, keep
  it alive for the Separator's life. Registry resolves presets with `by_preset`, ids with `get`.
- Model call reference: `tools/spike/src/main.rs` (`demix`, `network`, `normalise_peak`): SpecChunk to
  `ArrayView4`, `Engine::run`, back. Staged dsp API from #03; audio I/O from #04.
- Pipeline: `std::thread::scope`, `mpsc::sync_channel(1)` between stages; the engine stays on the calling thread.
  Make the model call injectable (a small trait over "run a batch") so tests can use fakes: identity, a fake that
  OOMs for batch > 1, a fake that cancels mid-run, a fake that errors.
- Tests run the committed `fixtures/onnx/tiny.onnx` on CPU through a `Host` built with a test registry (tiny entry,
  file placed into a temp `Cache` at the path `models::path` expects); see `crates/riff-stem-runtime/tests/load.rs`.
  check.sh exports `ORT_DYLIB_PATH` for CPU engine tests (L3 D12).
## Files to touch
- `crates/riff-stem-core/src/{lib,separator,pipeline,cancel}.rs` (focused files; names your call)
- `crates/riff-stem-core/Cargo.toml`, `crates/riff-stem-core/tests/separate.rs`
- `docs/debt.md` (spike row per D12)
## Steps
1. Options + `CancellationToken` + `Stems` (per stem: name, path or PCM).
2. Pipeline for both schemes: normalise, pad short input, staged chunks, residual stem, normalise, stems filter.
3. OOM retry (D8), progress (D10), cancel between batches; outputs via `write_stems` (`.part` + rename).
4. `separate()` free fn and docs on public items.
## Acceptance
- `cargo test -p riff-stem-core` passes, including: pipelined output bit-equal to sequential `Chunker::run` with a
  fake network (Roformer and MDX); OOM fake at batch 4 finishes with halves and equal output; batch-1 OOM gives kind
  OutOfMemory; cancel mid-run gives Cancelled and leaves no output files; progress is monotonic and ends at 1.0;
  unknown stem name is Input; tiny.onnx on CPU writes `<out>/<stem>.<name>.wav` for both stems; short input works.
- `bash scripts/check.sh` passes.
## Out of scope
CLI, JSON, sidecars/idempotency, URL/stdin naming (L4), real models (#07).
