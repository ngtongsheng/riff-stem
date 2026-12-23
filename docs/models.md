# Models

Which weights riff-stem ships, and the licence evidence for each decision (L5 #01). The UVR catalog models are not
shipped: riff-stem downloads them from UVR, see [UVR models](#uvr-models).

A preset ships only when its weights pass D1: an explicit grant by the weights' author or publisher (model card
`license:` tag, LICENSE file in the weights repo, or the author's written statement on the release page) of MIT,
Apache-2.0, BSD-2/3, ISC, CC0 or CC-BY-4.0. A code-only licence, NC/ND, GPL/AGPL, or a licence tag on somebody else's
mirror or re-export does not count. UVR's own README says so for its download list: "The MIT license covers the UVR code
only. It does not cover the libraries, programs, fonts, networks or models that UVR brings together."
(https://github.com/Anjok07/ultimatevocalremovergui/blob/master/README.md, checked 2026-12-16).

SDR figures on this page are the ones audio-separator 0.49.1 publishes (`audio-separator --list_models`), used only to
order candidates. Our own numbers are in [Quality](#quality).

## Quality

SDR on the 50 tracks of the MUSDB18-HQ test set, measured 2026-12-22 with the release binary on CUDA (RTX 5060 Ti
16 GB) by `tools/reference/eval_musdb.py`. The metric is uSDR over each whole song, `10*log10(sum(ref^2) / sum((ref -
est)^2))`, not museval/BSSEval v4. The instrumental reference is drums + bass + other. Values are median (mean) over
tracks, in dB. The dataset is research-only and is not redistributed.

| Model id (preset) | Precision | Vocals | Instrumental |
|---|---|---|---|
| `mel-roformer-vocals` (`best`) | fp32 | 11.605 (11.247) | 16.222 (15.753) |
| `mel-roformer-vocals` (`best`) | fp16 | 11.603 (11.244) | 16.224 (15.751) |
| `mdx-kuielab-a-vocals` (`fast`) | fp32 | 8.883 (8.331) | 14.400 (14.102) |
| `mdx-kuielab-a-vocals` (`fast`) | fp16 | 8.883 (8.335) | 14.401 (14.102) |

Both fp16 files stay: their median vocals loss against fp32 is under the 0.1 dB gate (P7). The registry records the fp16
median, the precision `auto` uses on CUDA.

## Picks

| Slot | Model id | File | Arch | Verdict |
|---|---|---|---|---|
| `best` | `mel-roformer-vocals` | `vocals_mel_band_roformer.ckpt` | `mel-band-roformer` | ships, MIT |
| `karaoke` | none | none | | **not shipped**: no karaoke candidate passes D1 (seven checked, table below) |
| BS-Roformer (id-only, D3) | none | none | `bs-roformer` | **not shipped**: no listed BS-Roformer vocal checkpoint passes D1 |
| `fast` | `mdx-kuielab-a-vocals` | `kuielab_a_vocals.onnx` | `mdx-net` | ships, MIT; D2 substitute, Voc_FT and both Kim vocal models fail D1 |

### `mel-roformer-vocals`

Download, hashes and yaml values: [spike.md, Model (D2)](spike.md#model-d2). Source
https://huggingface.co/KimberleyJSN/melbandroformer.

### `mdx-kuielab-a-vocals`

| Item | Value |
|---|---|
| Stems | `vocals` (model output, published SDR 9.6), `instrumental` (15.3) |
| Size, SHA-256 | 29,703,204 bytes, `daba83c2ee1afee9139766ad64c9b6808d6b6f092fff04bed3338be50baac721` (audio-separator `model-checksums.json`) |
| Same file as upstream | SHA-256 equals the LFS oid of `onnx_A/vocals.onnx` in https://github.com/kuielab/mdx-net-submission (branch `master`), the MIT-licensed weights repo |
| audio-separator download | https://github.com/nomadkaraoke/python-audio-separator/releases/download/model-configs/kuielab_a_vocals.onnx, fallback https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/kuielab_a_vocals.onnx |
| Params source | UVR https://raw.githubusercontent.com/TRvlvr/application_data/main/mdx_model_data/model_data_new.json, entry `5f6483271e1efb9bfb59e4a3e6d4d098` (MD5 of the file's last 10,240,000 bytes): n_fft 6144, dim_f 2048, dim_t 2^9 = 512, compensate 1.035, primary stem Vocals |
| Author's params | `configs.py` of the weights repo, `leaderboard_A` vocals: `dim_f` 2^11 = 2048, n_fft 2048 * 3 = 6144, hop 1024, chunk `hop * (2 * 2^8 - 1)` = 523,264 samples, i.e. 512 frames. The ONNX input is `[batch, 4, 2048, 512]`, opset 13: 512 frames confirmed (Voc_FT has 256) |
| Attribution to ship | MIT notice of the weights repo (`Copyright (c) 2021 AIcrowd`) and credit to the authors: Minseok Kim, Woosung Choi, Jaehwa Chung, Daewon Lee, Soonyoung Jung (KUIELab-MDX-Net, https://zenodo.org/records/5717356) |

Runtime files and checks (L5 #05, 2026-12-16; eval clip 68.03 s, RTX 5060 Ti 16 GB, `real_models.rs`). fp32 is the
authors' file unmodified; fp16 is `export.py --fp16` (fp32 IO). Reference: audio-separator 0.49.1, ONNX Runtime CPU,
`record_mdx.py --model kuielab_a_vocals.onnx --segment-size 512 --out mdx-kuielab-a-vocals`.

| | fp32 | fp16 |
|---|---|---|
| Size | 29,703,204 bytes | 14,869,924 bytes |
| SHA-256 | `daba83c2ee1afee9139766ad64c9b6808d6b6f092fff04bed3338be50baac721` | `429a1beaa91992e88985ddca342170a23feb3b9be1bc54c856422bec3f22474d` |
| SNR vs reference, vocals / instrumental, CUDA | 69.85 / 74.91 dB | 57.16 / 63.19 dB |
| SNR vs reference, vocals / instrumental, CPU | 69.85 / 74.91 dB | not run (CPU is fp32) |
| Median per-track SDR, vocals / instrumental, CUDA | 7.740 / 12.909 dB | 7.743 / 12.908 dB (D5 gate: pass) |
| VRAM per chunk (batch 1, `nvidia-smi` peak over idle) | 1974 MiB | 1324 MiB |

`kuielab_b_vocals.onnx` also passes D1 but is not picked: lower published SDR (9.0), and it was trained on the MUSDB18
test set ("Leaderboard B uses test dataset for training", https://github.com/kuielab/mdx-net/blob/main/README.md), which
would make the [MUSDB18-HQ numbers](#quality)
meaningless.

## UVR models

The 30 MDX-Net models in UVR's public download list run through `separate --model <id>`; the id is the UVR file stem.
Each file is downloaded from
`https://github.com/TRvlvr/model_repo/releases/download/all_public_uvr_models/<file>`, checked against the size and
SHA-256 pinned in the binary, never re-hosted or bundled, and listed with licence `unknown` (`docs/decisions.md`, L7
P3). D1 above decides only what riff-stem publishes and presets, so a file that fails it can still be a UVR entry.
`kuielab_a_vocals` is byte for byte the `fast` preset's fp32 file, but its UVR entry also says `unknown`.

26 VR Architecture models (v5 and v4) run the same way, after a one-time [conversion](architecture.md#vr-converter) on the
user's machine.

`models list --all` also lists the other 108 public UVR models as unsupported: 7 VR, 20 BS-Roformer, 15 Mel-Band
Roformer, 12 Roformer, 25 Demucs, 8 SCNet, 4 MDX23C and 17 of other architectures. VIP and gated entries are left out. The
7 VR ones are six VR6 models and `MGM_HIGHEND_v4`, whose pre-1.6 checkpoint torch refuses to load with
`weights_only=True`.

### Sources

| What | Repository and commit | File |
|---|---|---|
| Full model list | `Anjok07/ultimatevocalremovergui` @ `d086c9dc388dc563a7555ce1f46a1dbefa44c3d7` | `uvr6/data/model_catalog.json` |
| Public download lists | `TRvlvr/application_data` @ `08b5a45777dc75f03bec9f8e2c106023b3b0278c` | `filelists/download_checks.json` |
| MDX-Net parameters | same | `mdx_model_data/model_data_new.json` |
| VR parameters | same | `vr_model_data/model_data_new.json` |
| VR band layouts | `Anjok07/ultimatevocalremovergui`, same commit | `uvr6/archs/vr_network/modelparams` |

A model's parameters are the entry whose key is the MD5 of the file's last 10,240,000 bytes. For MDX-Net the hop (1024) and
the default overlap (0.25) are fixed in `build.py`. Graph length is 128 frames for `kuielab_b_drums`, 512 for five models and
256 for the other 24.

### Rebuild the snapshot

`tools/catalog/build.py` writes `uvr-models.toml`, `uvr-unsupported.toml` and `vr-layouts.toml` under
`crates/riff-stem-runtime/registry/`, which are compiled into the binary. It downloads any missing model file (about
1.46 GB for the MDX-Net models and 3.8 GB for the VR ones) to
`<scratch>/models/uvr/`, where `<scratch>` is `RIFF_STEM_SCRATCH`, else `<repo>/scratch`.

```bash
env -u PYTHONPATH uv run tools/catalog/build.py            # rewrite the two files
env -u PYTHONPATH uv run tools/catalog/build.py --check    # exit 1 if they are out of date
```

New UVR models need new commit pins in `build.py`, a rebuild, verification and a release. To verify, build the release
binary and make sure the eval clip `<scratch>/eval/mix.wav` exists, then:

```bash
export RIFF_STEM_SCRATCH=<scratch> RIFF_STEM_CACHE=<scratch>/cache
run="env -u PYTHONPATH uv run --project tools/reference python tools/catalog/verify_mdx.py"
$run reference                      # audio-separator on the CPU
bash scripts/gpu.sh $run compare    # riff-stem on CUDA, batch 1
env -u PYTHONPATH uv run tools/catalog/build.py    # put status and VRAM into the registry
```

Both steps skip models that already have a result; `--only <id>` redoes one.

VR models use `verify_vr.py`, with the same environment:

```bash
run="env -u PYTHONPATH uv run --project tools/reference python tools/catalog/verify_vr.py"
$run reference                      # audio-separator on the CPU, window 320, aggression 5
$run convert                        # .pth to ONNX on the CPU
bash scripts/gpu.sh $run compare    # riff-stem on CUDA, batch 1
env -u PYTHONPATH uv run tools/catalog/build.py
bash scripts/gpu.sh $run scaling    # optional, after another release build: batch and window 1024 VRAM
```

`scaling` only prints; it writes no file.

### Rebuild the converter lock file

After changing a dependency in the header of `converter/convert.py`:

```bash
env -u PYTHONPATH uv lock --script crates/riff-stem-runtime/converter/convert.py
```

Any change to a converter file changes its revision, so users download and convert their VR models again.

### MDX-Net verification

Measured 2026-12-22 on the 68.03 s eval clip: riff-stem on CUDA (RTX 5060 Ti 16 GB, fp32, batch 1) against
audio-separator 0.49.1 on the CPU. A model is `runtime-tested` when both stems reach 40 dB SNR; below that it would stay
`params-checked`, still runnable and reported as not verified.

**30 of 30 are `runtime-tested`, with no failures.** The lowest stem is 61.57 dB (`crowd` of
`UVR-MDX-NET_Crowd_HQ_1`). Per-model SNR and VRAM per chunk (753 to 4395 MiB) are in
`tools/catalog/mdx-parity.json`. This is parity with the reference, not separation quality: no SDR was measured for the
UVR models.

### VR verification

Measured 2026-12-23 on the same clip at window 320 and aggression 5: riff-stem on CUDA (fp32, batch 1) against
audio-separator 0.49.1 on the CPU with all band resampling forced to polyphase, as audio-separator does on Apple silicon.

**26 of 26 are `runtime-tested`.** The lowest stem is 46.77 dB (`woodwinds` of `17_HP-Wind_Inst-UVR`). Per-model SNR and
VRAM per chunk (1061 to 9155 MiB) are in `tools/catalog/vr-parity.json`. CPU tests
([`real_vr.rs`](../crates/riff-stem-core/tests/real_vr.rs)) also compare `--window 512`, `--aggression 0`, `--tta` and
`--post-process` with the reference. No SDR was measured.

Speed on the 68 s clip, RTX 5060 Ti 16 GB, model load included, as multiples of real time:

| Model | Speed |
|---|---|
| `UVR-DeNoise-Lite` | 36.3x |
| `UVR-De-Echo-Normal` | 15.5x |
| `UVR-DeEcho-DeReverb` | 11.8x |
| `13_SP-UVR-4B-44100-1` | 7.8x |
| `1_HP-UVR` | 5.3x |
| `8_HP2-UVR` | 2.6x |

The estimate batch planning uses at window 1024 (VRAM at 320 x 3.2) is higher than what these runs took, which is the safe
side.

## Licence evidence

All checked 2026-12-16. "No licence" for a Hugging Face repo means: `https://huggingface.co/api/models/<repo>` has no
`license` in `cardData` or `tags`, and the repo has no LICENSE file. For TRvlvr it means:
`https://api.github.com/repos/TRvlvr/model_repo` returns `"license": null` and the body of release
[`all_public_uvr_models`](https://github.com/TRvlvr/model_repo/releases/tag/all_public_uvr_models) is empty. Where a
Hugging Face file is cited, its LFS SHA-256 equals audio-separator's checksum for the listed file unless noted.

| File | Author | SDR (vocals / instr.) | Publisher | Licence found | D1 |
|---|---|---|---|---|---|
| **best** | | | | | |
| `vocals_mel_band_roformer.ckpt` | Kimberley Jensen | 12.6 / n/a | https://huggingface.co/KimberleyJSN/melbandroformer | `license: mit` in https://huggingface.co/KimberleyJSN/melbandroformer/raw/main/README.md (card tag only, no LICENSE file or training-data statement) | pass |
| **karaoke** | | | | | |
| `mel_band_roformer_karaoke_aufr33_viperx_sdr_10.1956.ckpt` | aufr33, viperx | 8.4 / 14.7 | TRvlvr release asset; audio-separator mirror | No licence on either release (mirror body: "a holding ground to upload large model files", https://github.com/nomadkaraoke/python-audio-separator/releases/tag/model-configs). No weights repo by either author found | fail: no licence |
| `mel_band_roformer_karaoke_becruily.ckpt` | becruily | not published | https://huggingface.co/becruily/mel-band-roformer-karaoke | No licence, no model card (`raw/main/README.md` returns "Entry not found") | fail: no licence |
| `mel_band_roformer_karaoke_gabox.ckpt` | Gabox | not published | https://huggingface.co/GaboxR67/MelBandRoformers (`melbandroformers/experimental/kar_gabox.ckpt`) | No licence, no model card | fail: no licence |
| `mel_band_roformer_karaoke_gabox_v2.ckpt` | Gabox | not published | https://huggingface.co/GaboxR67/MelBandRoformers (`melbandroformers/experimental/Karaoke_GaboxV2.ckpt`) | No licence, no model card | fail: no licence |
| `bs_roformer_karaoke_frazer_becruily.ckpt` | frazer, becruily | not published | https://huggingface.co/becruily/bs-roformer-karaoke | No licence, no model card | fail: no licence |
| `bs_roformer_karaoke_anvuew.ckpt` | anvuew | not published | https://huggingface.co/anvuew/karaoke_bs_roformer | `license: gpl-3.0` in https://huggingface.co/anvuew/karaoke_bs_roformer/raw/main/README.md | fail: GPL |
| `UVR_MDXNET_KARA.onnx` | UVR | 5.6 / 14.1 | TRvlvr release asset | No licence. MIT tags on third-party re-exports do not count | fail: no licence |
| `UVR_MDXNET_KARA_2.onnx` | UVR | 5.4 / 14.8 | TRvlvr release asset | No licence. `license:mit` on https://huggingface.co/musetric/uvr-mdxnet-kara2-onnx is a third party's tag | fail: no licence |
| `5_HP-Karaoke-UVR.pth`, `6_HP-Karaoke-UVR.pth` | UVR | 5.2 / 12.2, 4.6 / 13.0 | TRvlvr release assets | No licence (also VR arch, which riff-stem does not run) | fail: no licence |
| **BS-Roformer** | | | | | |
| `model_bs_roformer_ep_317_sdr_12.9755.ckpt` | viperx | 11.8 / 16.5 | TRvlvr release asset | No licence. `license:mit` on https://huggingface.co/clementoeee/bs-roformer-ep317-onnx is a third party's tag | fail: no licence |
| `model_bs_roformer_ep_368_sdr_12.9628.ckpt` | viperx | 12.1 / 16.3 | TRvlvr release asset | No licence | fail: no licence |
| `bs_roformer_vocals_revive_unwa.ckpt`, `_v2_unwa`, `_v3e_unwa` | unwa | not published | https://huggingface.co/pcunwa/BS-Roformer-Revive | No licence. Full card text has no grant; it says "This is a fine-tuning of the Viperx 1297 model", so a grant would also need viperx | fail: no licence |
| `bs_roformer_vocals_resurrection_unwa.ckpt` | unwa | not published | https://huggingface.co/pcunwa/BS-Roformer-Resurrection | No licence, no model card | fail: no licence |
| `bs_roformer_vocals_gabox.ckpt` | Gabox | not published | https://huggingface.co/GaboxR67/BSRoformerVocTest | No licence, no model card | fail: no licence |
| **fast** | | | | | |
| `UVR-MDX-NET-Voc_FT.onnx` | UVR | 10.2 / 15.4 | TRvlvr release asset | No licence; UVR's MIT excludes models (quote at the top) | fail: no licence |
| `Kim_Vocal_2.onnx` | Kimberley Jensen | 10.2 / 15.4 | TRvlvr release asset | No licence; no LICENSE in https://github.com/KimberleyJensen/kmdx-net_music-source-separation, and her MIT Hugging Face tag is on the Mel-Band model only. `mit` on Acapellas/Kim_Vocal_2.onnx and `apache-2.0` on diarizeapp/uvr-kim-vocal-2 are third parties' tags | fail: no licence |
| `Kim_Vocal_1.onnx` | Kimberley Jensen | 10.1 / 15.5 | TRvlvr release asset | As Kim_Vocal_2. Her MIT fork https://github.com/KimberleyJensen/mdx-net-submission holds only the KUIELab vocals files (same LFS oids), not this one | fail: no licence |
| `UVR_MDXNET_Main.onnx` | UVR | 10.2 / 15.4 | TRvlvr release asset | No licence | fail: no licence |
| `kuielab_a_vocals.onnx` | KUIELab | 9.6 / 15.3 | https://github.com/kuielab/mdx-net-submission (`onnx_A/vocals.onnx`, same SHA-256) | LICENSE: "MIT License / Copyright (c) 2021 AIcrowd / Permission is hereby granted, free of charge" (https://github.com/kuielab/mdx-net-submission/blob/master/LICENSE); README: "This repository contains the source code and pretrained models for MDX-Net's submission". The authors also publish `onnx_A.zip` as `cc-by-4.0`: "Uploaded files are trained parameters for KUIELab-MDX-Net." (https://zenodo.org/records/5717356; zip contents not hashed here) | pass |
| `kuielab_b_vocals.onnx` | KUIELab | 9.0 / 15.1 | same repo, branch `leaderboard_B` (`onnx/vocals.onnx`, same SHA-256) | MIT LICENSE on that branch, same text; `onnx_B.zip` is `cc-by-4.0` (https://zenodo.org/records/6513062) | pass, not picked |

The MIT file in the KUIELab weights repo carries AIcrowd's copyright line (challenge starter kit). The grant relied on
is that LICENSE in the repo the authors publish the weights from, corroborated by the authors' own CC-BY-4.0 Zenodo
record; the shipped attribution covers both.

## Publish

Owner only, on hold; required before any release. No agent handles the token. `tools/reference/stage_hf.py` fills `scratch/hf-upload/` with the four
registry files (size and SHA-256 checked) and the model card as `README.md`: 1,416,899,500 bytes (1.32 GiB), staged
2026-12-16. Before uploading, read `scratch/hf-upload/README.md`: the licence calls to accept are the KUIELab one (above)
and `mel-roformer-vocals` resting on a model-card tag alone.

```bash
uvx --from huggingface_hub hf auth login
uvx --from huggingface_hub hf upload ngtongsheng/riff-stem-models "C:/Users/PC/projects/riff-stem/scratch/hf-upload" . --repo-type model
```
