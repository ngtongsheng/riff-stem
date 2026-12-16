# Loop 01 spike report

## Model (D2)

Mel-Band Roformer vocals checkpoint by Kimberley Jensen, as audio-separator 0.49.1 lists it:
`Roformer Model: MelBand Roformer | Vocals by Kimberley Jensen` (`models.json` > `roformer_download_list`).

| Item | Value |
|---|---|
| Checkpoint | `vocals_mel_band_roformer.ckpt`, 913,106,900 bytes, SHA-256 `87201f4d31afb5bc79993230fc49446918425574db48c01c405e44f365c7559e` |
| Config | `vocals_mel_band_roformer.yaml`, SHA-256 `b958b29c8f7195f0d86bee6759a33980db675c4ecaf2fcaa80fa125828e6cd38` |
| Same file as upstream | SHA-256 equals the LFS oid of `MelBandRoformer.ckpt` in https://huggingface.co/KimberleyJSN/melbandroformer; audio-separator's `model-checksums.json` lists the same hash |
| audio-separator download | https://github.com/nomadkaraoke/python-audio-separator/releases/download/model-configs/vocals_mel_band_roformer.ckpt (and `.yaml`); the UVR release URL it falls back to returned 404 on 2026-12-16 |
| Licence | MIT. `license: mit` in the card of https://huggingface.co/KimberleyJSN/melbandroformer (README.md raw: https://huggingface.co/KimberleyJSN/melbandroformer/raw/main/README.md) and in https://huggingface.co/audiojs/mel-roformer (an fp16 ONNX export of the same checkpoint, `base_model: KimberleyJSN/melbandroformer`, `license: mit`). The upstream card has no LICENSE file and no training-data statement, so redistribution of the weights rests on that card tag alone (P-level licence call for the owner before L2 publishes it) |
| Paper | Wang et al., Mel-Band RoFormer, https://arxiv.org/abs/2310.01809 |

Yaml values (the model code is `audio_separator/separator/uvr_lib_v5/roformer/mel_band_roformer.py`):

| Group | Values |
|---|---|
| network | dim 384, depth 6, 60 mel bands, heads 8, dim_head 64, time/freq transformer depth 1 each, mask estimator depth 2, flash_attn true, stereo true, 1 stem (vocals), dropout 0 |
| STFT | n_fft 2048, hop 441, win 2048 (periodic Hann), center, reflect pad, not normalised; 1025 bins, layout rows 2050 |
| inference | `dim_t` 1101 so chunk = 441 * 1100 = 485,100 samples (11.0 s), `num_overlap` 1 so step = chunk |
| audio | 44.1 kHz stereo; `dim_f` 1024, `chunk_size` 352800 and `hop_length` 441 are unused by the Roformer path |

How audio-separator 0.49.1 runs it (read from `mdxc_separator.py`, mirrored in `tools/reference/goldens.py`):
peak-normalise the mix to 0.9 when its peak is above 0.9; chunks at `0, step, ...` with the last chunk moved to
`len - chunk` (no padding); weights `scipy.signal.windows.hamming(chunk)` (symmetric); `result / max(counter, 1e-10)`;
the Roformer path ignores `batch_size` (one chunk per forward call); the second stem is `mix - vocals`; each output
stem is peak-normalised to 0.9 again. The spectrogram layout for ONNX (D9) is in `fixtures/golden/dsp/params.json`:
`[batch, freq*2 + channel, time, 2]`, row = freq * 2 + channel, last axis `[real, imag]`.

### Reference stack (D1)

`audio-separator==0.49.1` without the `[gpu]` extra (it would add `onnxruntime-gpu` next to torch's CUDA 12 libraries),
Python 3.12, torch/torchaudio 2.7.0+cu128 (the first release with sm_120 kernels; `torch.cuda.get_device_capability()`
= (12, 0), a matmul ran), onnxruntime 1.32.0 (CPU), onnx 1.23.2, musdb 0.4.3, stempeg 0.2.6, numpy 2.5.5.
`onnx-weekly` (audio-separator's pin) is excluded by a uv override because it shares the `onnx` package directory.
`audioread` is added explicitly: audio-separator imports it but resolved librosa 1.0.1 no longer pulls it in.

### Reference baseline (PyTorch fp32, TF32 off, no autocast, batch 1, num_overlap 1, 7 chunks)

Eval clip: 10 MUSDB18 test previews, 68.03 s. Timing boundary = the `demix()` call (D4).

| | CUDA (RTX 5060 Ti) | CPU (20 threads) |
|---|---|---|
| demix warm median of 3 | 7.89 s | 59.25 s |
| demix first call | 24.14 s | 65.03 s |
| model load | 3.33 s | 3.20 s |
| in-memory pipeline / file pipeline (warm) | 8.35 s / 8.33 s | 61.06 s / 59.22 s |
| median SDR vs MUSDB truth, vocals / accompaniment | 11.381 / 14.592 dB | 11.381 / 14.593 dB |

CUDA vs CPU: vocals SNR 47.9 dB, instrumental 52.5 dB. Gate P8 target for Rust CUDA: warm demix <= 1.5 * 7.89 s = 11.83 s.
Raw numbers and settings: `scratch/ref/{cuda,cpu}/timing.json` (not committed).
