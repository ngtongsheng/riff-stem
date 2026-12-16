# Backlog

Everything after v0.1 that makes riff-stem the top rival to UVR. Each item becomes a loop or program when the
owner picks it; loops append new ideas here and never build them (P29). Order within a group = suggested priority.

## Match UVR
1. 4-stem and 6-stem separation (htdemucs via sevagh/demucs.onnx-style export, BS-Roformer 4-stem)
2. Vocal clean-up chain: de-reverb, de-echo, denoise models as presets
3. Ensemble: average, min or max of several models' spectrograms (UVR ensemble modes)
4. Chained passes in one call: vocals, then karaoke, then de-reverb
5. Model zoo breadth: MDX23C, SCNet, more VR-arch and MDX-Net models (UVR model_repo) where licences allow
6. Tuning flags: overlap, segment size, test-time augmentation, aggressiveness, post-process threshold
7. Custom model import: user `.onnx` plus a params file (and a separate converter for `.ckpt`/`.pth`)
8. MP3 output and loudness normalisation
9. Align tool: subtract an official instrumental from the mix to get clean vocals (UVR "Align")

## Beat UVR
1. Upscaling (AudioSR) behind its own spike: diffusion speed, ONNX export, licence (P28)
2. TensorRT execution provider for NVIDIA: likely the largest speed gain
3. Warm daemon `riff-stem serve`: model stays loaded between calls
4. MCP server for agents that prefer tools to shell commands
5. AMD and Intel GPUs on Linux (MIGraphX, OpenVINO, WebGPU builds of ort)
6. Streaming separation: stems start writing before the song ends
7. Public benchmark page: SDR and speed per model and GPU, rerun each release
8. DirectML on Windows for non-NVIDIA GPUs: use a 1.31+ ONNX Runtime DirectML dylib once one exists, or a separate API-24 set from NuGet 1.24.4. That set cannot share a process with the CUDA set (D5), so the device must be chosen before init. Dropped from the v0.1 `auto` chain in L3 #03
9. Direct-file URLs: runtime `YtDlp` hardcodes `-f bestaudio`, so a URL that points straight at an audio file fails (L4 #06)

## Ecosystem
1. riff-sing adopts `riff-stem-core` (one adapter implementing its `StemSeparator` trait; karaoke preset)
2. karaokefy: link in, backing track and timed lyrics out, built on riff-stem
3. Python bindings (pyo3) as a drop-in for audio-separator users
4. Docker image with CUDA for servers and agent sandboxes
5. Hugging Face Space demo
6. Matchering-style mastering (UVR ships it)
7. Fused attention in the ONNX export (ORT `MultiHeadAttention` contrib op or a fused SDPA pattern): fp32 needs 12.5 GB VRAM per chunk because attention is materialised (L1 #06)
