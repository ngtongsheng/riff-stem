---
tier: standard
why: follows L2's Voc_FT path; adds fp16 conversion and a registry entry
depends: [04]
---
# 05 `fast` preset: MDX-Net fp16 + registry entry
## Goal
`riff-stem separate --preset fast` runs the #01 fast pick (Voc_FT or a D2 substitute) from the registry, fp32 and
fp16 (if D5 passes), status `runtime-tested`.
## Context
- Skip: fast "not shipped" -> done with `skipped: licence`.
- L2 already proved Voc_FT parity (CPU + CUDA 70.45/74.89 dB, `docs/spike.md` MDX section, `real_models.rs`
  `VOC_FT` case loading the raw file, 2252 MiB VRAM per chunk). Registry `mdx-net` chunk fields: L2 D7 +
  `docs/decisions.md` L2 #05. A substitute needs its own params (UVR `model_data_new.json` by hash) and reference
  (`record_mdx.py`, parameterised by #03 if it took the MDX path, else do it here).
- fp16: `onnxconverter-common` `float16.convert_float_to_float16(keep_io_types=True)` (IO fp32, L1 D5); see how
  `export.py::write_fp16` does it and reuse.
## Files to touch
- `tools/reference/` (fp16 conversion for MDX, e.g. a flag on an existing script), `registry/models.toml`,
  `crates/riff-stem-core/tests/real_models.rs`, `docs/models.md`
## Steps
1. Copy/convert to `scratch/models/<id>.{fp32,fp16}.onnx` (fp32 = the original bytes; same sha256 as spike.md for
   Voc_FT).
2. Registry entry: preset `fast`, stems `vocals`, `instrumental`, `mdx-net` chunk, licence/source from
   `docs/models.md`, HF URLs, sizes, sha256, vram_per_chunk_mib per precision.
3. Switch the real_models MDX case to load through the registry id (as Mel does), add the fp16 D5 check; run through
   `gpu.sh`. fp16 fails D5: drop it, log.
4. Numbers to `docs/models.md`, `docs/decisions.md`.
## Acceptance
- `bash scripts/gpu.sh cargo test --release -p riff-stem-core --test real_models -- --ignored --nocapture` passes.
- `bash scripts/check.sh` passes.
## Out of scope
Other MDX models.
