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

## ONNX export (task 03)

`tools/reference/export.py` wraps `MelBandRoformer` so the graph starts after the STFT and ends before the iSTFT (D5).
The band gather, the network, the band scatter-add, the bands-per-bin average and the complex multiply are all inside
the graph in real arithmetic, so the output is the masked spectrogram, not the mask: Rust runs STFT, model, iSTFT.
The scatter-add is a constant-index Gather plus ReduceSum (2050 rows x max bands per row, short rows point at an
appended zero row), because ScatterElements with reduction is not supported by every execution provider.
torch 2.7.0 TorchScript exporter (`dynamo=False`), opset 17, constant folding on, `onnx.checker` full check passes.

| | `mel-roformer-vocals.fp32.onnx` | `mel-roformer-vocals.fp16.onnx` | `fixtures/onnx/tiny.onnx` |
|---|---|---|---|
| input | `mix_spec` float32 `[batch, 2050, 1101, 2]` | same | `mix_spec` float32 `[batch, 258, 129, 2]` |
| output | `stem_spec` float32 `[batch, 2050, 1101, 2]` | same | `stem_spec` float32 `[batch, 258, 129, 2]` |
| bytes | 914,216,408 | 458,105,093 | 2,056 |
| sha256 | `858157e686b5af462309fdd99328513c69c3402866a5672822688426ca079e66` | `35c2db665000d5bb8356260cd7ccab2055820b1a87bedfe964c063a44b85a3ad` | `9dca8c8dc77d07c7e035d422172fceba175b9b9e4b750e571f255d27a8d68207` |
| nodes | 6,025 (1,843 Constant, 493 Shape, 324 MatMul, 96 ReduceL2) | 6,029 | 22 |

Layout is params.json's (D9): row = freq * 2 + channel, last axis `[real, imag]`, 1101 frames = 485,100 samples / 441 + 1.
`batch` is the only dynamic axis. The node count is high (audiojs/mel-roformer reports ~826) because the
batch-dynamic reshapes trace as Shape/Gather/Unsqueeze/Concat chains and the exporter keeps 240 no-op
`Cast(to=FLOAT)` nodes; ORT folds both at session load. Export is deterministic (same sha256 on re-run).

fp16: `onnxconverter-common` 1.16 `convert_float_to_float16(keep_io_types=True)` with its default op block list only;
no extra op had to stay fp32. One fix after conversion: the converter retypes the outputs of those no-op casts to
fp16 but leaves `to=FLOAT`, which fails type inference; `export.py` retargets them to `FLOAT16`.

Tiny model: two linear layers (2 -> 8 -> 2, tanh) over the complex axis give a per-bin complex mask that is applied
to the input, `torch.manual_seed(0)` weights, scaled golden shape (n_fft 256, 129 frames). Same IO names, rank and
dtype as the real model; batch 3 runs. `.gitignore` gains `!fixtures/onnx/*.onnx` so it can be committed.

### Verification (`tools/reference/verify_onnx.py`, onnxruntime 1.32.0 CPU EP)

Cut-point tensors (`scratch/ref/chunks/spec/chunk{0,1,6}_spec_{in,out}.npy`) come from the PyTorch wrapper on the
recorded waveform chunks. Wrapper + torch STFT/iSTFT vs the recorded `chunk*_out_cpu.npy` waveforms:
134.3 / 133.7 / 130.8 dB (bar 60 dB), so the cut is faithful.

| chunk | fp32 SNR | fp32 max abs err | fp16 SNR | fp16 max abs err |
|---|---|---|---|---|
| 0 | 126.5 dB | 7.6e-5 | 44.4 dB | 2.43 |
| 1 | 126.0 dB | 1.3e-4 | 44.6 dB | 2.55 |
| 6 (tail) | 122.4 dB | 2.7e-4 | 41.6 dB | 2.46 |

fp32 passes (bar SNR >= 60 dB or max abs err <= 2e-4). Batch 2 (chunks 0 and 1 stacked) matches batch 1 within
1.3e-4. fp16 has no bar here (task 06 decides with SDR). Caveat: ORT's CPU EP lacks fp16 kernels for some ops and
runs them in fp32 through inserted casts, so CUDA EP fp16 numbers may be lower. Raw report:
`scratch/ref/chunks/spec/verify.json`; logs `scratch/logs/03-{export,verify}.log`.

## Engine and CUDA libraries (task 05)

`riff-stem-engine` wraps `ort =2.0.0-rc.15` (ONNX Runtime 1.31, api-31). Step 0, prebuilt binaries: `ort-sys` downloads one
set per feature combination. With `cuda` + `directml` on Windows x64 it picks
`x86_64-pc-windows-msvc+cuda13,tensorrt,nvrtx,directml` (build log of `cargo build -vv`: "looking for prebuilt binaries
matching feature set: cuda13, directml"), so both providers ship in one set and no separate `directml` feature is
needed. The CUDA flavour (12 or 13) is detected from `nvcc` or `ORT_CUDA_VERSION`; here it detected CUDA 13 from the
installed toolkit. Features by target: Windows `cuda` + `directml`, Linux `cuda`, macOS `coreml`. Cached download:
475 MiB in `%LOCALAPPDATA%\ort.pyke.io\dfbin\`.

Provider behaviour: ort's default is to log and fall back to CPU when registration fails. `Engine::load` marks the
provider `error_on_failure`, so a missing DLL or driver is `Error::ProviderRegistration` with ONNX Runtime's message,
and `active_device()` is the requested device. ort rc.15 has no call that lists the providers a session actually
uses, so this is registration-level proof: nodes ONNX Runtime cannot place on the provider still run on CPU. CUDA
EP gets `use_tf32` set explicitly (default off, `Options::tf32`); DirectML runs with the memory pattern and parallel
execution off, as ONNX Runtime requires.

Test layout note: cargo 1.100 puts test executables in `target/<profile>/build/<crate>/<hash>/out/`, not in
`target/<profile>/deps/`, so `ort`'s `copy-dylibs` leaves the provider DLLs where no test runs. The `#[ignore]` GPU tests
copy `onnxruntime_providers_*.dll` and `DirectML.dll` beside the test exe first. The CLI binary is unaffected (cargo
uplifts it to `target/<profile>/` next to the copies). L3's `load-dynamic` replaces this.

### CUDA libraries (D7)

Installed with `uv venv scratch/cuda-libs` and `uv pip install` (Windows x64 wheels from PyPI, 2026-12-16). Exact pins:

| Wheel | Version | DLLs ort needs (installed size) |
|---|---|---|
| `nvidia-cuda-runtime` | 13.5.76 | `cudart64_13.dll` (0.5 MiB) |
| `nvidia-cublas` | 13.11.0.59 | `cublas64_13.dll` (43 MiB), `cublasLt64_13.dll` (441 MiB) |
| `nvidia-cufft` | 12.5.0.65 | `cufft64_12.dll` (225 MiB) |
| `nvidia-cudnn-cu13` | 9.29.0.40 | `cudnn64_9.dll` and 7 `cudnn_*64_9.dll` engines (576 MiB total) |
| pulled in as dependencies | `nvidia-cuda-nvrtc` 13.5.79, `nvidia-nvjitlink` 13.5.79 | NVRTC (107 MiB) and nvJitLink (99 MiB) |

Total installed: about 1.5 GiB (`nvidia/cu13` 933 MiB, `nvidia/cudnn` 577 MiB). ort's Windows list
(`ep::cuda::CUDA_DYLIBS`, `CUDNN_DYLIBS`) is `cudart64_13`, `cublasLt64_13`, `cublas64_13`, `cufft64_12` and the eight
cuDNN 9 libraries. The CUDA 13 wheels keep their DLLs in `nvidia/cu13/bin/x86_64`, so `scripts/gpu.sh` now also adds
`x86_64` directories to PATH (the `bin`-only search missed them).

### Engine results (RTX 5060 Ti, `bash scripts/gpu.sh cargo test -p riff-stem-engine -- --ignored`)

| Model | Provider | Chunk 0 SNR vs PyTorch fp32 | Wall time of the 2 tests |
|---|---|---|---|
| fp32 `mel-roformer-vocals.fp32.onnx` | CUDA, TF32 off | 124.8 dB | 13.6 s for both incl. load and first run |
| fp16 `mel-roformer-vocals.fp16.onnx` | CUDA | 44.3 dB | |

Tiny model on DirectML matches the CPU EP within 1e-3 (ignored test). Timing proper is task 06.

## Spike benchmark and gate (task 06)

`tools/spike` (`riff-stem-spike`, release build) runs the full Rust path on the eval clip: WAV read (`hound`), mix
peak-normalised to 0.9 when above 0.9, `riff-stem-dsp` chunking + STFT, `riff-stem-engine` model call, iSTFT and
overlap-add, instrumental = mix - vocals, each stem normalised again, float32 WAV write. Chunk settings come from
`scratch/ref/cuda/timing.json` (hop 441, dim_t 1101, num_overlap 1, batch 1); TF32 off on the CUDA EP. Timing
boundary = the demix call (chunk loop incl. STFT/iSTFT and the instrumental subtraction, D4); warm = median of 3
after one cold call. VRAM = whole-GPU `nvidia-smi memory.used` sampled every 200 ms, peak minus the idle value
before load (AI stack stopped by `gpu.sh`). Input shorter than one chunk is zero-padded to a full chunk (fixed-shape
graph, D5) and the output trimmed; the eval clip does not hit this.

Run: `bash scripts/spike-run.sh windows` (2026-12-16). Raw lines: `scratch/spike/windows/results.jsonl`.

| Row | Warm demix (median of 3) | vs PyTorch CUDA | Cold (load + first) | Full pipeline (warm) | RTF | SNR vs PyTorch vocals / instr | SDR vs truth vocals / instr | VRAM peak over idle |
|---|---|---|---|---|---|---|---|---|
| windows cuda fp32 | 6.57 s | 0.83x | 10.18 s | 6.73 s | 10.35 | 47.88 / 52.48 dB | 11.381 / 14.593 dB | 12547 MiB |
| windows cuda fp16 | 3.28 s | 0.42x | 5.60 s | 3.39 s | 20.72 | 45.01 / 49.61 dB | 11.373 / 14.596 dB | 6435 MiB |
| windows directml fp32 | 7.71 s | 0.98x | 11.40 s | 7.85 s | 8.82 | 47.88 / 52.48 dB | 11.381 / 14.593 dB | 12733 MiB |
| windows cpu fp32 | 69.18 s | 8.76x | 72.21 s | 69.62 s | 0.98 | 47.88 / 52.48 dB | 11.381 / 14.593 dB | n/a |
| PyTorch CUDA fp32 (reference) | 7.89 s | 1.00x | 26.90 s | 8.47 s | 8.62 | (reference) | 11.381 / 14.592 dB | not sampled |
| PyTorch CPU fp32 (reference) | 61.27 s | 7.76x | 69.75 s | 61.37 s | 1.11 | 47.9 / 52.5 dB | 11.381 / 14.593 dB | n/a |

SNR is against PyTorch **CUDA** fp32. Every ORT fp32 row lands on 47.88 / 52.48 dB, the same as PyTorch CPU vs
PyTorch CUDA: ORT fp32 matches PyTorch's CPU maths to ~120 dB (task 03), so the remaining gap is PyTorch CUDA's own
kernel rounding, not the Rust path. SDR matches the reference to 0.001 dB.

### Obvious-cause check: CUDA arena growth

The first matrix run measured CUDA fp32 at 16.42 s (2.08x, gate FAIL) with 14.7 GB VRAM over idle on the 16 GB card.
An ORT profile (`scratch/spike/profile/`) showed every node on `CUDAExecutionProvider` except 349 shape ops on CPU
(5 ms per chunk), so no CPU fallback; release build; the input copy is 18 MB per chunk. The cause was ORT's default
CUDA arena growth (`kNextPowerOfTwo`) pushing VRAM to the card's limit, where the Windows driver pages memory:
`arena_extend_strategy = kSameAsRequested` gives 6.53-6.57 s and 12.5 GB. TF32 on with the default arena only reached
13.58 s, so precision was not the issue. `riff-stem-engine` now sets `kSameAsRequested` for CUDA (see
`docs/decisions.md`). Pre-fix table: `scratch/spike/windows-before-arena-fix.md`.

### Verdict

**Gate P8: PASS.** CUDA fp32 SNR vs PyTorch CUDA fp32 = 47.88 dB vocals, 52.48 dB instrumental (bar >= 40 dB), and
warm demix 6.57 s vs PyTorch CUDA 7.89 s (0.83x; bar <= 1.5 x 7.89 = 11.83 s).

**fp16 (P7): default on GPU.** SDR change vs fp32: vocals -0.008 dB (11.373 vs 11.381), instrumental +0.003 dB
(14.596 vs 14.593), both within 0.1 dB. fp16 is 2.0x faster than fp32 (3.28 s) and needs about half the VRAM
(6.4 GB). Its SNR vs PyTorch is 45.0 / 49.6 dB, so goldens and parity tests stay on fp32.

Notes for later loops:
- fp32 needs 12.5 GB VRAM over idle per 11 s chunk: the graph materialises attention (MatMul + Softmax), PyTorch uses
  fused SDPA. 8 GB cards need fp16 or a fused-attention export (backlog).
- DirectML fp32 is within 2% of PyTorch CUDA and gives the same SNR, a usable fallback for non-NVIDIA Windows GPUs.
- CPU EP is 13% slower than PyTorch CPU (69.2 s vs 61.3 s in the current `scratch/ref/cpu/timing.json`, ORT default threads on 20 logical cores); not gated.
- Linux row: owner action (`bash scripts/spike-run.sh linux` appends here). Mac CoreML row: L6.

## MDX-Net scheme (L2 #02)

Source: `audio_separator/separator/architectures/mdx_separator.py` and `uvr_lib_v5/stft.py` of audio-separator 0.49.1, read
from the installed package. Machine-readable record, with every formula: `fixtures/golden/mdx/params.json`.

### Model

| Item | Value |
|---|---|
| File | `UVR-MDX-NET-Voc_FT.onnx`, 66,762,490 bytes, SHA-256 `534b2070fcc7df514b13ef660dc8cbb328679c2374d04354a5c42bb14ecce111` (equals `model-checksums.json` of audio-separator) |
| Download | https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/UVR-MDX-NET-Voc_FT.onnx (audio-separator tries its own mirror first); kept in `$RIFF_STEM_SCRATCH/models/audio-separator/`, local only |
| Parameters (UVR `model_data_new.json`, found by the MD5 of the last 10,240,000 bytes) | `compensate` 1.021, `mdx_dim_f_set` 3072, `mdx_dim_t_set` 8, `mdx_n_fft_scale_set` 7680, primary stem Vocals |
| Derived | n_fft 7680, dim_f 3072, dim_t 2^8 = 256, hop 1024 (arch default `hop_length`), chunk 1024 * 255 = 261,120 samples (5.92 s), trim 3840, gen_size 253,440 |
| Run settings | segment_size 256 (must equal dim_t, else audio-separator falls back to onnx2torch), overlap 0.25, batch 1, denoise off, `invert_using_spec` false, normalisation 0.9 (never amplifies) |
| ONNX I/O | input `input` float32 `[batch, 4, 3072, 256]`, output `output` float32 same shape (the stem spectrogram itself, not a mask) |
| Licence evidence | Not established. `TRvlvr/model_repo` has no licence (GitHub `license: null`) and no release notes; the UVR repo (https://github.com/Anjok07/ultimatevocalremovergui) says its MIT licence "covers the code, not the ... models" and tells users to check each model's own licence; its THIRD_PARTY_NOTICES.md lists only the KUIELab MDX-Net code (MIT, https://github.com/kuielab/mdx-net), nothing for Voc_FT weights. audio-separator is MIT but that does not cover the weights. Treat as unclear = not shipped until L5 finds an explicit grant |

### Scheme

- Spectrogram layout `[batch, 4, dim_f, dim_t]`: plane = channel * 2 + (0 real, 1 imag), so `[L re, L im, R re, R im]`;
  then frequency bin 0..3071 of the 3841 one-sided bins; then frame. Different from the Roformer layout. Built by
  `torch.stft(n_fft 7680, hop 1024, periodic Hann, center, reflect)`, planes permuted, bins above dim_f dropped.
- Before the model, bins 0, 1, 2 of every plane are zeroed. After the model the bins above dim_f are zero-filled and
  `torch.istft(center=True)` gives hop * (frames - 1) = chunk_size samples. No mask, no multiply with the input.
- Chunking: `pad = gen_size + trim - (N % gen_size)`; mixture = trim zeros, mix, pad zeros; step =
  `int((1 - overlap) * chunk)` = 195,840; chunk starts `range(0, len(mixture), step)`, so the last chunks run past the
  end and are zero-padded on the right (no tail chunk moved back, unlike Roformer). Weights `numpy.hanning(actual)`
  with `actual = end - start` (a short last chunk gets its own shorter window); `result / divider` without epsilon
  (0/0 only in the trimmed edges); crop `[trim:-trim][:N]`. Short input needs no special case.
- Pipeline: mix scaled to 0.9 in place only if its peak is above 0.9; vocals = `demix(mix) * peak` where peak is the
  ORIGINAL peak, so above 0.9 the vocals come out peak / 0.9 too loud (eval clip peak 0.9925); instrumental =
  `mix - vocals * compensate`, the only place `compensate` (1.021) applies; both stems are normalised to 0.9 again when
  above it. The match-mix demix (overlap 0.02, no model) only feeds `invert_using_spec`, which is off: skip it.
- `batch_size` never changes results (each chunk is a batch of 1 split by `batch_size`).

### Goldens and reference

`tools/reference/goldens_mdx.py`: committed scaled set in `fixtures/golden/mdx/` (n_fft 256, hop 64, dim_f 96, dim_t 32,
compensate 1.021, 201 KB) and the model-size set in `$RIFF_STEM_SCRATCH/golden/mdx/` (the real parameters). Both are
checked against audio-separator's own `stft`, `stft.inverse`, `demix` and `separate` with the gain network
patched in as the ONNX session: STFT, iSTFT and short-input/pipeline parity 300 dB (bit-identical, capped), demix at
overlap 0.25 / 0.5 at 150-158 dB. Gate is 90 dB.

`tools/reference/record_mdx.py` (ORT CPU EP, 20 threads, eval clip 68.03 s, 16 chunks): warm demix median 15.54 s
(cold first call 17.85 s, model load 3.45 s, in-memory pipeline 16.44 s), median SDR vs MUSDB truth vocals 9.313 dB,
accompaniment 13.828 dB (Roformer: 11.38 / 14.59). Files in `$RIFF_STEM_SCRATCH/ref/mdx-cpu/`: `vocals.wav`,
`instrumental.wav`, `timing.json` (names the model sha256), `chunk0_spec_in.npy` / `chunk0_spec_out.npy`
(`[1, 4, 3072, 256]`, post zeroing for the input).

## Core parity (L2 #07)

`crates/riff-stem-core/tests/real_models.rs` (ignored; `bash scripts/gpu.sh cargo test --release -p riff-stem-core --test real_models -- --ignored --nocapture`). Eval clip `mix.wav` (68.03 s) through `Separator::separate_file` / `separate_pcm`, RTX 5060 Ti 16 GB, model server stopped, 2026-12-16. Mel-Roformer uses the embedded registry (fp16/fp32 hard-linked into `$RIFF_STEM_SCRATCH/cache`); Voc_FT uses an injected registry entry (D7 schema). Mel references: `ref/cpu/{vocals,instrumental}.wav` (PyTorch CPU fp32). Voc_FT references: `ref/mdx-cpu/file-pipeline/` (see docs/decisions.md for why not `ref/mdx-cpu/{vocals,instrumental}.wav`).

| Row | Vocals / instrumental SNR | Bar | `separate_file` | Batch | VRAM over idle |
|---|---|---|---|---|---|
| Mel-Roformer CPU fp32 | 92.95 / 97.55 dB | 80 dB | 66.5 s | 1 | n/a |
| Mel-Roformer CUDA fp32 | 92.94 / 97.54 dB | 40 dB | 6.70 s | 1 | 12404 MiB |
| Mel-Roformer CUDA fp16 | 48.17 / 52.77 dB | 40 dB | 3.63 s | 2 | 11908 MiB |
| Voc_FT CPU fp32 | 70.45 / 74.89 dB | 60 dB | 14.4 s | 1 | n/a |
| Voc_FT CUDA fp32 | 70.45 / 74.89 dB | 40 dB | 2.60 s | 1 | 2252 MiB |

Voc_FT's SNR is capped by the 16-bit reference files (a 16-bit rounding of core's own output scores 77 / 82 dB). The CUDA fp32 Mel row matches the CPU reference at 93 dB, far above the spike's 47.88 dB against PyTorch CUDA: the spike's gap was PyTorch CUDA's own rounding.

Warm `separate_pcm` (one cold call, then median of 3), the spike's "full pipeline (warm)" boundary:

| Row | Cold | Warm (3 runs) | Median | Limit (spike x 1.10) | Spike |
|---|---|---|---|---|---|
| Mel-Roformer CUDA fp16 (batch 2) | 3.37 s | 3.15 / 3.15 / 3.15 s | 3.15 s | 3.73 s | 3.39 s |
| Mel-Roformer CUDA fp32 (batch 1) | 6.58 s | 6.43 / 6.44 / 6.44 s | 6.44 s | 7.40 s | 6.73 s |
| Voc_FT CUDA fp32 (batch 1, informational) | 2.24 s | 2.20 / 2.20 / 2.20 s | 2.20 s | | |

Core is 7% (fp16) and 4% (fp32) faster than the spike.

OOM retry (CUDA fp32, Mel-Roformer, batch forced to 4): model calls ran 4, 2, then 1 chunk per call (7 calls at 1); the output is bit-identical to a batch-1 run. ORT's messages: see docs/decisions.md. Two bugs surfaced and were fixed in this task: the unbounded CUDA arena made the OOM unrecoverable, and the cuDNN engine libraries were not preloaded, so Voc_FT could not run on CUDA.
