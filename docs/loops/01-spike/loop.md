# Loop 01: Spike and workspace
Program: 01-v0-1
Orchestrator: frontier
## Goal
Prove on the Windows RTX 5060 Ti that Mel-Band Roformer vocals runs on `ort` with a Rust STFT and chunk
overlap-add: fp32 output SNR >= 40 dB vs PyTorch, CUDA wall time <= 1.5x PyTorch CUDA (gate P8), and measure
fp16 SDR loss (P7). Leaves a working Cargo workspace, CI, `scripts/check.sh`, `scripts/gpu.sh`, the PyTorch
reference + export tooling, `stemsplit-dsp`, `stemsplit-engine`, and `docs/spike.md` with the gate verdict.

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P3 | `ort` `=2.0.0-rc.15`; STFT/iSTFT and overlap-add in Rust outside the graph; only `stemsplit-engine` names `ort` | see program | candle, tract |
| P4 | Python only under `tools/reference` (uv) | see program | |
| P7 | fp16 becomes the GPU default only if SDR loss < 0.1 dB vs fp32 | see program | |
| P8 | Gate on Windows CUDA: fp32 SNR >= 40 dB vs PyTorch fp32 and warm wall time <= 1.5x PyTorch CUDA. Fail: task 06 `blocked: needs owner` with numbers + recommendation | see program | auto-switch to burn |
| P21 | Eval audio = MUSDB18 7 s previews, local `scratch/` only | see program | |
| P22 | Runs on the Windows desktop (git-bash). Linux/Mac numbers are optional rows | see program | |
| P23 | Every GPU command through `bash scripts/gpu.sh <cmd...>` | see program | |
| P24 | Edition 2024, `unsafe_code = "forbid"`, `thiserror` in libraries | see program | |
| P25 | `bash scripts/check.sh` before every commit; CI matrix ubuntu/windows/macos-14 | see program | |
| P26 | `loop/01-spike` worktree, merge into `dev`, push `dev`; never push `main` | see program | |
| P30 | No dialogs, no tokens, injectable paths, network tests `#[ignore]` | see program | |
| D1 | Reference stack: `uv` project in `tools/reference` pinning Python 3.12, `torch==2.8.0` + `torchaudio==2.8.0` from the cu128 index (Blackwell sm_120 support), `audio-separator[gpu]==0.49.1` (latest 2026-12-01; if unavailable use the newest 0.49.x and log it), `musdb`, `onnx`, `onnxruntime-gpu`, `numpy`. Lockfile committed | reproducible reference on the RTX card | conda, system Python |
| D2 | Model = the Mel-Band Roformer vocals checkpoint by KimberleyJSN as audio-separator lists it (the same one huggingface.co/audiojs/mel-roformer exported). Task 02 records the exact filename, yaml and licence evidence in `docs/spike.md` | owner's default preset P5 | BS-Roformer (L5) |
| D3 | Eval clip = the first 10 MUSDB18 test-subset previews (7 s each, from `musdb.DB(download=True, subsets="test")`), concatenated to one 44.1 kHz stereo WAV (~70 s) with matching concatenated vocals/accompaniment ground truth and a JSON of track offsets. All in `scratch/eval/` | one realistic clip that exercises chunk overlap; per-track SDR by offsets | real songs (licence) |
| D4 | Metrics: SNR(ref, out) = 10*log10(sum(ref^2)/sum((ref-out)^2)) over both channels per stem; SDR = the same formula against MUSDB ground truth, the median over the 10 tracks. Timing = warm separation of the eval clip excluding model/session load, median of 3 runs; cold time (incl. load) recorded too | simple, reproducible, matches the leaderboard style ("SDR" as in museval's global variant) | museval BSS-eval v4 (slow) |
| D5 | The ONNX graph takes and returns spectrogram tensors with fixed shapes for one chunk (batch dim dynamic); IO stays fp32 in both the fp32 and fp16 exports (the fp16 model casts inside) | fixed shapes suit CoreML/TensorRT; one Rust code path for both precisions | fp16 IO |
| D6 | Chunking/overlap-add follows audio-separator 0.49.1's Roformer path (`mdxc_separator.py` demix in the venv) exactly: chunk size and `num_overlap` from the model yaml, its fade/window and its normalisation. Ported from the installed source, not from memory | the 40 dB bar needs the same maths | own scheme |
| D7 | Spike CUDA libraries: ort's prebuilt `cuda` build plus NVIDIA CUDA 13 runtime, cuBLAS and cuDNN 9 DLLs installed from NVIDIA's PyPI wheels into a separate `uv` venv `scratch/cuda-libs`; `scripts/spike-run.sh` puts their folders on PATH. Exact wheel names and versions recorded in `docs/spike.md` for L3 (P10) | no toolkit install; the same source L3 can manage | CUDA toolkit installer |
| D8 | Goldens: small synthetic DSP goldens (`.npy`, < 300 KB total) committed in `fixtures/golden/dsp/`; a tiny ONNX test model (< 50 KB, same IO contract D5) committed in `fixtures/onnx/`; everything model-sized stays in `scratch/` and tests needing it skip with a note | CI without weights | |

## Tasks
| # | Task | Status | Depends | Tier |
|---|---|---|---|---|
| 01 | Workspace, CI, check.sh, gpu.sh | todo | | standard |
| 02 | PyTorch reference, eval clip, goldens | todo | 01 | standard |
| 03 | Mel-Roformer ONNX export + verify | todo | 02 | frontier |
| 04 | stemsplit-dsp: STFT, iSTFT, Roformer chunking | todo | 02 | frontier |
| 05 | stemsplit-engine: ort sessions + providers | todo | 03 | standard |
| 06 | Spike benchmark + gate report | todo | 04, 05 | frontier |

## Owner actions
- Before #01: Windows toolchain (program Owner actions, steps 1-4).
- After #06 (optional, not gating): boot omarchy and run `bash scripts/spike-run.sh linux`; on the Mac run
  `bash scripts/spike-run.sh macos`. Each appends a row to `docs/spike.md`.

## Log
<!-- one line per event: YYYY-MM-DD · #NN · result · next -->
2026-12-13 · loop · planned · #01
