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
- Decisions D1-D4, D6, D8-D10 in `docs/loops/01-spike/loop.md`. Start with `bash scripts/gpu.sh --restore`.
- Run Python as `uv run --project tools/reference python tools/reference/<script>.py` from the repo root (matches the
  allow rules; never `cd` first).
- audio-separator runs Roformer models through its MDXC architecture (`separator/architectures/mdxc_separator.py`
  in the installed package). Read that file in the venv for the chunking, STFT parameters and normalisation;
  do not rely on memory.
- `pyproject.toml`: `[tool.uv] environments` = Windows x64 + Linux x64 only (D1); torch from the cu128 index via
  `[tool.uv.sources]`. Check `ffprobe -version` first; if missing mark `blocked: owner ffmpeg` (program Owner
  actions 3).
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
4. Read the model code and write the spectrogram layout (D9) plus STFT settings into
   `fixtures/golden/dsp/params.json`.
5. `record.py --device cuda|cpu`: separate `scratch/eval/mix.wav` with audio-separator fp32 (`use_autocast=False`,
   TF32 off, batch size and overlap recorded), write `scratch/ref/<device>/vocals.wav` + `instrumental.wav`.
   Timing per D4: wrap the demix call (warm median of 3, `torch.cuda.synchronize()`), plus full-pipeline and cold
   times, into `scratch/ref/<device>/timing.json` with all settings. Save the waveform chunks (the model's forward
   input and output, which are waveforms: the STFT is inside the model) for chunks 0, 1 and the last one as `.npy`
   in `scratch/ref/chunks/`. Task 03 records the spectrogram-level tensors. Run the CUDA variant via
   `bash scripts/gpu.sh`.
6. `goldens.py`: DSP goldens per D8. Committed (`fixtures/golden/dsp/`, < 300 KB): scaled-down parameters,
   `torch.stft`/`istft` on a 0.5 s synthetic stereo signal (sines + noise, fixed seed) and the full chunk/overlap-add
   (the reference demix logic, re-implemented with the same maths and checked against audio-separator's on one real
   case) with the deterministic gain network. Same goldens at the model's real parameters into `scratch/golden/`.
## Acceptance
- `uv run --project tools/reference python tools/reference/eval_clip.py` and `... record.py --device cpu` succeed;
  `bash scripts/gpu.sh uv run --project tools/reference python tools/reference/record.py --device cuda` succeeds.
- `params.json` names the spectrogram layout; `goldens.py` writes both golden sets.
- `scratch/ref/cuda/timing.json` and `scratch/ref/cpu/timing.json` exist; CUDA vs CPU vocals SNR >= 30 dB
  (sanity: the same model on both devices).
- `du -sh fixtures/golden/dsp` < 300 KB; `bash scripts/check.sh` still passes.
## Out of scope
- ONNX export (task 03), any Rust code.
