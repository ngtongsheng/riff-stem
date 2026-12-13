---
tier: standard
why: Python glue around audio-separator, but pins, CUDA wheels and exact recorded tensors must be right for every later parity test
depends: [01]
---
# 02 PyTorch reference, eval clip, goldens
## Goal
A reproducible `uv` project in `tools/reference` that builds the eval clip, runs the PyTorch Mel-Roformer reference
on CUDA and CPU with timings, records per-chunk network tensors and small DSP goldens.
## Context
- Decisions D1-D4, D6, D8 in `docs/loops/01-spike/loop.md`.
- audio-separator runs Roformer models through its MDXC architecture (`separator/architectures/mdxc_separator.py`
  in the installed package). Read that file in the venv for the chunking, STFT parameters and normalisation;
  do not rely on memory.
- `pyproject.toml` must also resolve on macOS arm64 and Linux: use uv platform markers / `[tool.uv.sources]` so
  torch comes from the cu128 index on Windows and Linux and from PyPI on macOS (owner reruns on other OS later).
## Files to touch
- `tools/reference/pyproject.toml`, `tools/reference/uv.lock`, `tools/reference/README.md`
- `tools/reference/eval_clip.py`, `tools/reference/record.py`
- `fixtures/golden/dsp/` (generated), `docs/spike.md` (create: model section only)
## Steps
1. `uv sync` in `tools/reference`; verify `torch.cuda.is_available()` and `torch.cuda.get_device_capability()`
   (expect (12, 0)) through `bash scripts/gpu.sh`.
2. `eval_clip.py`: download MUSDB18 previews (test subset) into `scratch/musdb-preview/`, write
   `scratch/eval/mix.wav`, `vocals.wav`, `accompaniment.wav` (first 10 tracks concatenated, 44.1 kHz stereo f32)
   and `offsets.json`.
3. Identify the model (D2): find the KimberleyJSN Mel-Band Roformer vocals entry in audio-separator's model list;
   record filename, yaml values (chunk size, num_overlap, n_fft, hop, dim, depth, bands) and licence evidence (URLs)
   in `docs/spike.md`.
4. `record.py --device cuda|cpu`: separate `scratch/eval/mix.wav` with audio-separator (fp32), write
   `scratch/ref/<device>/vocals.wav` + `instrumental.wav`; time warm separation (median of 3, model loaded once) and
   cold; write `scratch/ref/<device>/timing.json`. Also hook the model forward to save the network input and output
   tensors of chunks 0, 1 and the last chunk as `.npy` in `scratch/ref/chunks/`, plus the STFT input waveform of
   those chunks. Run the CUDA variant via `bash scripts/gpu.sh`.
5. DSP goldens into `fixtures/golden/dsp/` (< 300 KB total): `torch.stft`/`istft` with the model's exact settings on
   a 1 s synthetic stereo signal (sines + noise, fixed seed), and the full chunk/overlap-add of a 20 s synthetic
   signal with an identity "network" (mask of ones) so Rust can test the scheme without weights. Include a JSON of
   parameters.
## Acceptance
- `cd tools/reference && uv run python eval_clip.py && uv run python record.py --device cpu` succeed;
  `bash scripts/gpu.sh uv run --project tools/reference python tools/reference/record.py --device cuda` succeeds.
- `scratch/ref/cuda/timing.json` and `scratch/ref/cpu/timing.json` exist; CUDA vs CPU vocals SNR >= 30 dB
  (sanity: the same model on both devices).
- `du -sh fixtures/golden/dsp` < 300 KB; `bash scripts/check.sh` still passes.
## Out of scope
- ONNX export (task 03), any Rust code.
