---
tier: standard
why: parameterise two working scripts; regression is checked against existing outputs
depends: [01]
---
# 02 Export and reference scripts take any Roformer checkpoint
## Goal
`export.py` and `record.py` take `--model <registry id>` and work for any Mel-Band Roformer checkpoint (and are shaped
so #04 can add BS-Roformer), with `mel-roformer-vocals` output unchanged.
## Context
- Skip rule: if `docs/models.md` Picks has no new Roformer model (karaoke and BS-Roformer both "not shipped" or the
  karaoke pick is MDX), mark this task done with log `skipped: no new Roformer pick`.
- `tools/reference/export.py` hard-codes `vocals_mel_band_roformer.ckpt` and wraps `MelBandRoformer.forward` in
  `RoformerCore`; `record.py` runs audio-separator on `scratch/eval/mix.wav` for that checkpoint. Read both fully
  and `tools/reference/README.md`. Decisions D5, D6, D11.
- Model weights download into `$RIFF_STEM_SCRATCH/models/audio-separator/` via audio-separator.
## Files to touch
- `tools/reference/export.py`, `tools/reference/record.py`, `tools/reference/README.md`, maybe one small
  `tools/reference/models.py` (id -> checkpoint file, yaml, arch, output paths)
## Steps
1. Add a small table keyed by registry id (`mel-roformer-vocals` + the #01 Roformer picks): checkpoint file, arch.
   Output paths become `scratch/models/<id>.{fp32,fp16}.onnx`, `scratch/ref/<id>/<device>/...`; keep the existing
   Mel paths working (default `--model mel-roformer-vocals` writes where it wrote before, or migrate and update
   `crates/riff-stem-core/tests/real_models.rs` references in the same task).
2. Read the model yaml for chunk params (`n_fft`, `hop`, `dim_t`, `num_overlap`) and print them as a registry
   `[model.chunk]` snippet.
3. Re-export `mel-roformer-vocals`: sha256 of the fp32 file equals `registry/models.toml`, or (if the exporter is
   not byte-stable) waveform cut-point SNR still >= 60 dB and the fp16 SNR unchanged; say which in the log.
## Acceptance
- `env -u PYTHONPATH uv run --project tools/reference python tools/reference/export.py --model mel-roformer-vocals`
  passes its built-in checks; step 3 holds.
- `env -u PYTHONPATH uv run --project tools/reference python tools/reference/export.py --tiny` still writes an
  identical `fixtures/onnx/tiny.onnx` (`git diff --exit-code fixtures/`).
- `bash scripts/check.sh` passes.
## Out of scope
BS-Roformer graph (#04). Registry edits.
