---
tier: standard
why: reading audio-separator's MDX path and recording it through its own functions; mirrors L1 #02
depends: [01]
---
# 02 MDX-Net reference + scaled goldens
## Goal
The MDX-Net scheme of audio-separator 0.49.1 is written down and recorded: parameters for `UVR-MDX-NET-Voc_FT`,
the spectrogram layout, a full-clip CPU reference, and committed scaled goldens that #03 ports against.
## Context
- Decisions D1, D6, D7 in `docs/loops/03-core/loop.md`. Pattern to copy: `tools/reference/goldens.py` and
  `record.py` (Roformer); `fixtures/golden/dsp/params.json` (layout record, L1 D9); `docs/spike.md` model section.
- Source of truth: the installed `audio_separator/separator/architectures/mdx_separator.py` and its STFT helper in
  the `tools/reference` venv, plus the model data entry for Voc_FT (n_fft, dim_f, dim_t, compensate, hop). Read it;
  do not rely on memory. Defaults to record: segment size, overlap (0.25 expected), batch size, denoise off,
  padding/trim, window, normalisation, how the secondary stem is formed and where `compensate` applies.
- UVR's ONNX takes the spectrogram (STFT outside the graph), so it fits P3. The model file stays in
  `$RIFF_STEM_SCRATCH/models/audio-separator/` (local only; licence is L5's call).
- Deterministic network for goldens (L1 D8): per-bin, per-frame gain `g(f,t) = 0.5 + 0.4*sin(0.37*f + 0.11*t)`
  on the MDX layout, so offset, trim and fade bugs show. Committed goldens < 300 KB, scaled parameters through the
  same code path; model-size set in `$RIFF_STEM_SCRATCH/golden/mdx/`.
## Files to touch
- `tools/reference/goldens.py` (MDX sets) or a new `tools/reference/goldens_mdx.py`
- `tools/reference/record.py` (`--model voc_ft`, CPU) or a new `record_mdx.py`
- `fixtures/golden/mdx/` (new: `params.json`, raw LE f32 files)
- `docs/spike.md` (new section "MDX-Net scheme (L2 #02)": params, layout, licence evidence as found)
## Steps
1. Read the MDX path; write `fixtures/golden/mdx/params.json`: every parameter, tensor layout
   (`[batch, channel*2 + re/im?, dim_f, dim_t]` as the code really orders it), chunk/step/trim formulas.
2. Goldens: STFT layout, chunked output at overlap 0.25 and one other overlap, short input; each checked against
   audio-separator's own demix with the gain network patched in (as goldens.py does).
3. Record Voc_FT on CPU on the eval clip: `$RIFF_STEM_SCRATCH/ref/mdx-cpu/{vocals,instrumental}.wav`, `timing.json`,
   chunk 0 spectrogram in/out `.npy`.
## Acceptance
- Golden script exits 0 with its self-check against audio-separator; `du -sh fixtures/golden/mdx` < 300K.
- `$RIFF_STEM_SCRATCH/ref/mdx-cpu/timing.json` exists and names the model file sha256.
- `bash scripts/check.sh` passes.
## Out of scope
Rust code, MDX fp16, registry entries, other MDX models.
