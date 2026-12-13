---
tier: frontier
why: end-to-end integration, fair benchmarking against PyTorch and the program's go/no-go judgment
depends: [04, 05]
---
# 06 Spike benchmark + gate report
## Goal
`tools/spike` separates the eval clip end to end with `riff-stem-dsp` + `riff-stem-engine`, measures quality and
speed per device and precision, and `docs/spike.md` states the P8 gate verdict and the P7 fp16 decision.
## Context
- Decisions P7, P8, D3, D4, D7, D10. Start with `bash scripts/gpu.sh --restore`; run the matrix as a background
  command logging to `scratch/logs/` (D10). References in `scratch/ref/` and ground truth in `scratch/eval/` (task 02); models in
  `scratch/models/` (task 03). Read `docs/spike.md` sections written by tasks 02, 03, 05.
- Fairness (D4): same eval clip, chunk/overlap/batch settings read from `scratch/ref/cuda/timing.json`, the same
  demix timing boundary, TF32 off, warm median of 3, AI stack stopped (`gpu.sh`) for both sides, nothing else on
  the GPU. Report full-pipeline times too.
- WAV I/O in the spike via `hound` (dev tool only; L2 builds real I/O).
## Files to touch
- `tools/spike/Cargo.toml`, `tools/spike/src/main.rs` (workspace member, `publish = false`)
- `scripts/spike-run.sh` (`windows|linux`: on a fresh machine runs `uv sync`, `eval_clip.py`, `record.py`,
  `export.py`, then the spike matrix; reuses existing `scratch/` outputs. `macos` is added in L6 and downloads models
  from Hugging Face)
- `docs/spike.md` (results + verdict), `docs/debt.md`, `docs/decisions.md` (append), `docs/backlog.md` (append only)
## Steps
1. Spike binary: `riff-stem-spike --model <onnx> --device <d> --input scratch/eval/mix.wav --out <dir>`; writes
   vocals and instrumental (instrumental = mix - vocals unless the model outputs it; follow the reference) and a
   JSON line with timings, active device, peak VRAM if available (`nvidia-smi --query-gpu=memory.used` sampled).
2. Matrix on Windows: CUDA fp32, CUDA fp16, DirectML fp32, CPU fp32. Through `bash scripts/gpu.sh`.
3. Metrics per row (D4): SNR vs PyTorch CUDA fp32 reference per stem, SDR vs ground truth (median of 10 tracks),
   warm and cold time, real-time factor, VRAM.
4. `docs/spike.md` results table, then the verdict:
   - Gate P8 = PASS only if CUDA fp32 SNR >= 40 dB on vocals and instrumental AND CUDA fp32 warm time <= 1.5x
     PyTorch CUDA warm time (`scratch/ref/cuda/timing.json`).
   - fp16 = default on GPU only if its SDR is within 0.1 dB of fp32; write the decision.
5. Gate FAIL: first check the obvious causes (CPU fallback, debug build, wrong threads, IO copies). If it still
   fails, mark this task `blocked: needs owner: gate P8 failed (<numbers>); recommended: <burn spike | accept gap |
   other>` and stop. Do not lower the bar.
## Acceptance
- `cargo build --release -p riff-stem-spike` succeeds; `bash scripts/spike-run.sh windows` fills the Windows rows.
- `docs/spike.md` has the table, the gate verdict with the two numbers it compares, and the fp16 decision.
- `bash scripts/check.sh` passes.
## Out of scope
- CLI, downloads, Linux row (owner action), Mac row (L6), more models.
