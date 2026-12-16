---
tier: standard
why: runs prepared ignored tests on the GPU and records numbers; judgment only if a bar fails
depends: [01, 06]
---
# 07 Real-model parity, OOM retry, benchmark
## Goal
Ignored tests prove core on the real models matches the references, the OOM retry works on a real CUDA failure, and
core is no slower than the spike. Numbers land in `docs/spike.md`.
## Context
- Decisions D1, D8, P15 in `docs/loops/03-core/loop.md`. Assets in `$RIFF_STEM_SCRATCH`
  (`C:/Users/PC/projects/riff-stem/scratch`, from #01/#02). Tests skip with a note when assets are absent.
- Every GPU command through `bash scripts/gpu.sh <cmd...>`; start with `bash scripts/gpu.sh --restore`. Long runs in
  the background with logs in `$RIFF_STEM_SCRATCH/logs/`.
- Cache for these tests: `$RIFF_STEM_SCRATCH/cache` (managed ORT + CUDA libs download there once); place model files
  at the `models::path` location by hard link or copy from `$RIFF_STEM_SCRATCH/models/`. Mel-Roformer uses the
  embedded registry; Voc_FT uses a test registry entry (D7 schema) with its sha256 and size.
- Spike numbers to beat (docs/spike.md): fp16 CUDA full pipeline warm 3.39 s, fp32 6.73 s on the 68.03 s eval clip.
## Files to touch
- `crates/riff-stem-core/tests/real_models.rs` (new, all `#[ignore]`)
- `crates/riff-stem-engine/src/error.rs` (OOM strings, only if the real message differs)
- `docs/spike.md` (section "Core parity (L2 #07)"), `docs/decisions.md` (VRAM per chunk for Voc_FT)
## Steps
1. Write the tests; run `bash scripts/gpu.sh cargo test --release -p riff-stem-core --test real_models -- --ignored --nocapture`.
2. OOM: fp32 Mel-Roformer forced to batch 4 on CUDA (12.5 GB per chunk on 16 GB) must OOM, retry down to 1 and
   finish with output equal to the batch-1 run; record ORT's message.
3. Record Voc_FT VRAM per chunk (nvidia-smi peak over idle, as the spike did) and timings.
## Acceptance
- Mel-Roformer, eval clip, `separate_file` vs `$RIFF_STEM_SCRATCH/ref/cpu/` stems: CPU fp32 >= 80 dB; CUDA fp32
  >= 40 dB; CUDA fp16 >= 40 dB (vocals and instrumental).
- Voc_FT vs `ref/mdx-cpu/`: CPU fp32 >= 60 dB; CUDA fp32 >= 40 dB.
- OOM retry test passes on CUDA.
- Warm fp16 CUDA `separate_pcm` median of 3 <= 3.39 s x 1.10; fp32 <= 6.73 s x 1.10.
- A failed bar: one fix attempt on the obvious cause, then `blocked: <numbers>` with a recommendation.
- `bash scripts/check.sh` passes (ignored tests excluded).
## Out of scope
New models, fp16 MDX export, PyTorch CUDA reference, Linux/Mac rows.
