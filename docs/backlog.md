# Backlog

Everything after v0.1 that makes sstem the top rival to UVR. Each item becomes a loop or program when the
owner picks it; loops append new ideas here and never build them (P29). Order within a group = suggested priority.

## Match UVR
1. 4-stem and 6-stem separation (htdemucs via sevagh/demucs.onnx-style export, BS-Roformer 4-stem)
2. Vocal clean-up chain: de-reverb, de-echo, denoise models as presets (they run by `--model` today)
3. Ensemble: average, min or max of several models' spectrograms (UVR ensemble modes)
4. Chained passes in one call: vocals, then karaoke, then de-reverb
5. Model zoo breadth: MDX23C, SCNet, VR6 (UVR model_repo) where licences allow
6. Tuning flags: segment size (needs UVR's PyTorch conversion of MDX-Net graphs) and post-process threshold
7. Custom model import: user `.onnx` plus a params file (and a separate converter for `.ckpt`/`.pth`)
8. Loudness normalisation (LUFS), beyond the peak normalisation of v0.1
9. Align tool: subtract an official instrumental from the mix to get clean vocals (UVR "Align")
10. `karaoke` preset, slipped from v0.1 on licence (evidence: `docs/models.md`). Unblocked by a written MIT, Apache-2.0 or
    CC-BY-4.0 grant from the author of one of: aufr33 + viperx Mel-Band karaoke (both authors), becruily Mel-Band karaoke,
    becruily + frazer BS karaoke (both), Gabox karaoke v1/v2, or UVR for `UVR_MDXNET_KARA` / `KARA_2`. anvuew's BS karaoke
    needs a relicence from GPL-3.0
11. BS-Roformer vocals (id-only), slipped from v0.1 on licence. Unblocked by such a grant from viperx for ep_317 or ep_368,
    from unwa for Resurrection (unwa + viperx for Revive, a viperx fine-tune), or from Gabox for BS vocals. Not evaluated,
    outside audio-separator 0.49.1's list, but tagged MIT in UVR's `uvr6/data/model_catalog.json` on 2026-12-16: ZFTurbo
    BS-Polarformer vocals and XLANCE MSR vocals
12. GUI and stem player: the app splits, plays and exports (loop 13), and has Settings, an installer and CI (loop 14). Left:
    docs pages with screenshots and the release (loop 16)

## Beat UVR
1. Upscaling (program loop 15 spikes Apollo; AudioSR not evaluated) behind its own spike: diffusion speed, ONNX export, licence (P28)
2. TensorRT execution provider for NVIDIA: likely the largest speed gain
3. Warm daemon `sstem serve`: model stays loaded between calls
4. MCP server for agents that prefer tools to shell commands
5. AMD and Intel GPUs on Linux (MIGraphX, OpenVINO, WebGPU builds of ort)
6. Streaming separation: stems start writing before the song ends
7. Public benchmark page: SDR and speed per model and GPU, rerun each release
8. DirectML on Windows for non-NVIDIA GPUs: use a 1.31+ ONNX Runtime DirectML dylib once one exists, or a separate API-24 set from NuGet 1.24.4. That set cannot share a process with the CUDA set (D5), so the device must be chosen before init. Dropped from the v0.1 `auto` chain in L3 #03
9. Direct-file URLs: runtime `YtDlp` only selects audio-only formats (`-f ...bestaudio`), so a URL that points straight at an audio file fails (L4 #06)

## Ecosystem
1. riff-sing adopts `sstem-core` (one adapter implementing its `StemSeparator` trait; karaoke preset)
2. karaokefy: link in, backing track and timed lyrics out, built on sstem
3. Python bindings (pyo3) as a drop-in for audio-separator users
4. Docker image with CUDA for servers and agent sandboxes
5. Hugging Face Space demo
6. Matchering-style mastering (UVR ships it)
7. Fused attention in the ONNX export (ORT `MultiHeadAttention` contrib op or a fused SDPA pattern): fp32 needs 12.5 GB VRAM per chunk because attention is materialised (L1 #06)
