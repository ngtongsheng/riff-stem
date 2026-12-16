---
tier: frontier
why: new network wrapper for a different band-split graph, plus a registry schema change
depends: [03]
---
# 04 BS-Roformer (id-only)
## Goal
The #01 BS-Roformer pick runs through `riff-stem separate --preset <id>` with parity >= 40 dB vs audio-separator,
registry entry `runtime-tested` with no preset (D3).
## Context
- Skip: BS-Roformer "not shipped" in `docs/models.md` -> done with `skipped: licence`. Then still do nothing else
  (no optional-preset change without a user).
- Decisions D3, D5, D6, D11. `export.py` after #02; its `RoformerCore` mirrors `MelBandRoformer.forward` between
  STFT and iSTFT (band gather, network, scatter-add, bins average, complex multiply in the graph). BS-Roformer
  (`bs_roformer.py` in the installed audio-separator 0.49.1 `uvr_lib_v5`/roformer package) splits by contiguous
  frequency ranges with no overlap averaging; read its `forward` from the installed source, not memory.
  IO contract stays L1 D5 (`mix_spec` -> `stem_spec`, same layout), so Rust only needs the arch name.
- Registry: `crates/riff-stem-runtime/src/registry.rs` (`ChunkParams::from_raw` arch match, `by_preset`,
  duplicate-preset check), CLI users of `preset`: `crates/riff-stem/src/models_cmd.rs`, `contract.rs`
  (`preset: String` in `models list`). Contract changes need the schema fixture update + semver bump (L4 D3);
  prefer serialising a missing preset in a way that keeps the schema, or bump minor and update the fixture.
## Files to touch
- `tools/reference/export.py` (+ `models.py` if #02 made it), `crates/riff-stem-runtime/src/registry.rs`,
  `crates/riff-stem/src/{models_cmd.rs,contract.rs}` (+ schema fixture if it changes), `registry/models.toml`,
  `crates/riff-stem-core/tests/real_models.rs`, `docs/models.md`
## Steps
1. BS-Roformer core wrapper in the exporter; export fp32 + fp16; cut-point waveform SNR >= 60 dB vs the PyTorch model
   (export.py's own check); record the audio-separator CPU reference.
2. Registry: arch `bs-roformer` -> `ChunkParams::Roformer`; `preset` optional (`Option<String>`), duplicate check
   only on present presets; unit tests for both.
3. Registry entry (id-only), real_models case, fp16 per D5, status `runtime-tested`, numbers in `docs/models.md`
   and `docs/decisions.md` (as #03 steps 3-6).
## Acceptance
- `bash scripts/gpu.sh cargo test --release -p riff-stem-core --test real_models -- --ignored --nocapture` passes.
- `cargo run -q -p riff-stem -- models list --json` lists the model with no preset.
- `bash scripts/check.sh` passes.
## Out of scope
Making BS-Roformer a preset or the default.
