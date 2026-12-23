# tools/reference

Dev-only Python (uv). PyTorch reference, eval clip, golden recorder and ONNX export for riff-stem. Never shipped (P4). The
only Python that runs on a user's machine is the VR converter in `crates/riff-stem-runtime/converter/`.
Windows x64 and Linux x64 only (D1); the Mac row moves to L6.

Scripts read and write scratch under `RIFF_STEM_SCRATCH` (default `<repo>/scratch`).

Run from the repo root, never `cd` first. Prefix with `env -u PYTHONPATH` on the Windows desktop (the system Python
leaks `PYTHONPATH`).

```bash
uv sync --project tools/reference                      # needs ffmpeg/ffprobe on PATH (musdb/stempeg)
env -u PYTHONPATH uv run --project tools/reference python tools/reference/eval_clip.py
env -u PYTHONPATH uv run --project tools/reference python tools/reference/record.py --device cpu
bash scripts/gpu.sh env -u PYTHONPATH uv run --project tools/reference python tools/reference/record.py --device cuda
env -u PYTHONPATH uv run --project tools/reference python tools/reference/goldens.py
env -u PYTHONPATH uv run --project tools/reference python tools/reference/stage_hf.py
cargo build --release -p riff-stem                     # eval_musdb.py runs this binary
bash scripts/gpu.sh env -u PYTHONPATH uv run --project tools/reference python tools/reference/eval_musdb.py --model mel-roformer-vocals --precision fp16
```

| Script | Writes |
|---|---|
| `eval_clip.py` | `scratch/musdb-preview/`, `scratch/eval/{mix,vocals,accompaniment}.wav` + `offsets.json` (D3) |
| `record.py` | `scratch/ref/<device>/{vocals,instrumental}.wav` + `timing.json`; `scratch/ref/chunks/` (waveform model input/output of chunks 0, 1, last); `scratch/ref/cuda_vs_cpu.json` once both devices ran |
| `goldens.py` | `fixtures/golden/dsp/` (committed, scaled parameters) and `scratch/golden/` (real parameters); each set is checked against audio-separator's own demix |
| `goldens_vr.py` | `fixtures/golden/vr/` (committed): band split and merge, aggression, post-process and TTA from audio-separator's `spec_utils`, on synthetic data; needs no model |
| `record_vr.py` | `scratch/ref/uvr-<model>/file-pipeline/` + `quick.json` for one VR model on the CPU, with polyphase band resampling; `--window`, `--aggression`, `--tta`, `--post-process` and `--out` for other settings. Read by `tests/real_vr.rs` |
| `verify_vr_onnx.py` | `scratch/ref/vr-onnx/`: VR checkpoints converted by the shipped converter, ONNX Runtime against PyTorch on the CPU |
| `metrics.py` | SNR and median per-track SDR (D4) |
| `eval_musdb.py` | `scratch/musdb-eval/<model>/<precision>/`: per-track stems and `score.json`, then `scores.json` (vocals and instrumental median and mean SDR, wall time) over the 50 MUSDB18-HQ test tracks in `scratch/musdb18hq/test`; a rerun skips scored tracks. Research-only data, stays in scratch |
| `stage_hf.py` | `scratch/hf-upload/`: every registry file (size + sha256 checked) and `hf-model-card.md` as `README.md`, for the owner's `hf upload` (`docs/models.md`, Publish) |

Notes:
- `record.py --device cpu` hides the GPU (`CUDA_VISIBLE_DEVICES=-1`); `--device cuda` fails if audio-separator does not pick CUDA.
- fp32 gate settings are fixed in the script: TF32 off, no autocast, no `torch.compile`. They are written to `timing.json`.
- Model weights download to `scratch/models/audio-separator/` on first use (~913 MB).
- `onnxruntime` is the CPU build on purpose: CUDA EP parity is proven in Rust (tasks 05-06), so torch's CUDA 12 libraries never share a venv with CUDA 13 ones.
- Golden files are raw little-endian float32; `params.json` in each golden directory names the shapes and the spectrogram layout (D9).
