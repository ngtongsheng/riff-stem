---
tier: standard
why: export + parity + registry entry following an established path (L1/L2)
depends: [02]
---
# 03 `karaoke` preset
## Goal
The #01 karaoke pick runs through `riff-stem separate --preset karaoke` with parity >= 40 dB vs audio-separator,
registry entry `runtime-tested`, fp16 only if it passes D5.
## Context
- Skip: karaoke "not shipped" in `docs/models.md` -> done with `skipped: licence` (D12; #01 wrote the backlog item).
- Decisions D4, D5, D6, D11, P7. Registry format and per-arch chunk fields: `registry/models.toml`,
  `crates/riff-stem-runtime/src/registry.rs`. Parity harness: `crates/riff-stem-core/tests/real_models.rs`
  (Mel and Voc_FT cases; references under `$RIFF_STEM_SCRATCH/ref/`). VRAM per chunk: measured as in L1/L2
  (`docs/spike.md`, `vram_per_chunk_mib`).
- Roformer pick: `export.py --model <id>`, `record.py --model <id> --device cpu` (#02). MDX pick (`UVR_MDXNET_KARA*`):
  it is already ONNX; follow the Voc_FT path (`record_mdx.py`, L2 D7 `mdx-net` chunk fields from UVR
  `model_data_new.json` by hash, `docs/spike.md` MDX section) and make the fp16 file with `onnxconverter-common`
  (IO stays fp32, L1 D5), parameterising `record_mdx.py` by model like #02 did for Roformer.
## Files to touch
- `tools/reference/` (scripts as above), `registry/models.toml`, `crates/riff-stem-core/tests/real_models.rs`,
  `docs/models.md`
## Steps
1. Export fp32 + fp16 to `scratch/models/<id>.{fp32,fp16}.onnx`; record the audio-separator CPU reference.
2. Stem order and names per D4 from the yaml/params target.
3. Add the registry entry: preset `karaoke`, stems, chunk, licence + source from `docs/models.md`, files with
   `url = https://huggingface.co/ngtongsheng/riff-stem-models/resolve/main/<file>`, size, sha256, vram_per_chunk_mib.
4. Add a real_models case (CUDA fp32 parity >= 40 dB per stem; fp16 SNR vs fp32 per D5). Run
   `bash scripts/gpu.sh cargo test --release -p riff-stem-core --test real_models -- --ignored --nocapture`.
5. fp16 fails D5: remove its `files.fp16` entry (auto falls back to fp32, `load.rs::choose_precision`), log it.
6. Set status `runtime-tested`; add numbers to `docs/models.md` and `docs/decisions.md`.
## Acceptance
- The ignored real_models run passes on the RTX desktop through `gpu.sh`; AI stack comes back.
- `bash scripts/check.sh` passes (registry unit test parses the manifest).
## Out of scope
SDR on MUSDB18-HQ (#08). README/SKILL text (#06).
