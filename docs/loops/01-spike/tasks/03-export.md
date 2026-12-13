---
tier: frontier
why: surgery on a Roformer model to cut STFT out of the graph and export attention/rotary ops that match PyTorch to 1e-4
depends: [02]
---
# 03 Mel-Roformer ONNX export + verify
## Goal
`tools/reference/export.py` produces fp32 and fp16 ONNX models of the network core (spectrogram in, mask or
spectrogram out, per D5) that match PyTorch on the recorded chunk tensors, plus a tiny test model for CI.
## Context
- Decisions D2, D5, D8. Recorded tensors in `scratch/ref/chunks/` (task 02).
- Prior art to read, not copy blindly: https://huggingface.co/audiojs/mel-roformer (MIT, export script, ~826 ops,
  verified within 1e-5..2e-4 of PyTorch). The model class lives in the installed audio-separator package
  (`uvr_lib_v5/roformer` or equivalent); wrap it so `forward` starts after the STFT and ends before the iSTFT.
- Opset >= 17. Fixed chunk shapes; batch dimension dynamic.
## Files to touch
- `tools/reference/export.py`, `tools/reference/verify_onnx.py`
- `fixtures/onnx/tiny.onnx` (+ its generator in `export.py --tiny`)
- `docs/spike.md` (export section)
## Steps
1. Wrap the model, export fp32 to `scratch/models/mel-roformer-vocals.fp32.onnx`; run `onnx.checker`.
2. fp16 variant via onnxconverter-common / `float16` conversion keeping fp32 IO
   (`keep_io_types=True`) → `.fp16.onnx`; if conversion breaks an op, keep that op in fp32 (block list) and log it.
3. `verify_onnx.py`: run both with onnxruntime (CUDA EP through `bash scripts/gpu.sh`, then CPU) on the recorded
   chunk inputs; report max abs error and SNR vs the recorded PyTorch outputs.
4. Tiny model: same IO names and rank, a few small layers, < 50 KB, deterministic weights.
5. Record in `docs/spike.md`: IO names, shapes, dtypes, file sizes, sha256, op count, errors.
## Acceptance
- fp32 ONNX vs PyTorch on all recorded chunks: SNR >= 60 dB (or max abs err <= 2e-4), on CPU EP and CUDA EP.
- fp16 ONNX vs PyTorch: SNR reported (no bar here; task 06 decides with SDR).
- `fixtures/onnx/tiny.onnx` < 50 KB; `bash scripts/check.sh` passes.
## Out of scope
- Other models (L5), Rust code, uploading anything.
