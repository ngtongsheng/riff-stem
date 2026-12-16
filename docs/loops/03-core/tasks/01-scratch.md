---
tier: standard
why: mechanical script edits plus long reference runs that must be checked, no design
depends: []
---
# 01 Shared scratch + regenerate reference assets
## Goal
Every `tools/reference` script resolves scratch through `RIFF_STEM_SCRATCH` (default `<repo>/scratch`), and the
shared scratch `C:/Users/PC/projects/riff-stem/scratch` holds the L1 assets again: eval clip, PyTorch CPU reference,
fp32 + fp16 ONNX exports with chunk tensors.
## Context
- Decision D1 in `docs/loops/03-core/loop.md`. L1's scratch was deleted with its worktree; the main checkout has none.
- Script table and run commands: `tools/reference/README.md`. Run with `env -u PYTHONPATH` (Windows desktop python leaks PYTHONPATH).
- Scripts with hard-coded `REPO / "scratch"`: `eval_clip.py`, `export.py`, `goldens.py`, `record.py`, `verify_onnx.py` (grep for more).
- Do not run `goldens.py` against a different checkout: it also writes committed `fixtures/golden/dsp/` (run it from the worktree; it must leave those files byte-identical).
- PyTorch CUDA reference is not needed in this loop (parity bars in #07 are against the CPU reference).
## Files to touch
- `tools/reference/paths.py` (new: `SCRATCH` from env or default) and the scripts above
- `tools/reference/README.md` (one line on `RIFF_STEM_SCRATCH`)
## Steps
1. Add `paths.py`; replace each script's scratch constant with it. No other behaviour change.
2. `export RIFF_STEM_SCRATCH=C:/Users/PC/projects/riff-stem/scratch`; `uv sync --project tools/reference`.
3. Run `eval_clip.py`, `record.py --device cpu`, `export.py`, `verify_onnx.py`, then `goldens.py` (long runs in the
   background with logs in `$RIFF_STEM_SCRATCH/logs/`).
## Acceptance
- `$RIFF_STEM_SCRATCH/eval/offsets.json`, `ref/cpu/timing.json`, `models/mel-roformer-vocals.{fp32,fp16}.onnx`,
  `ref/chunks/spec/chunk0_spec_in.npy` exist; the two onnx sha256 equal `registry/models.toml` (export is deterministic).
- `verify_onnx.py` exits 0 (fp32 bar).
- `git status --short fixtures/` is empty after `goldens.py`.
- `bash scripts/check.sh` passes.
## Out of scope
PyTorch CUDA record, CUDA libs in `scratch/cuda-libs`, any Rust change.
