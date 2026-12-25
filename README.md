# sstem

Split a song into vocals and instrumental with one command. sstem is a command-line tool written in Rust, built to
be called by scripts and coding agents as much as by people. It takes audio files, globs, links (YouTube and other
sites yt-dlp supports) or stdin, and downloads the models, GPU libraries, yt-dlp, deno and uv it needs on first use.

```sh
sstem separate song.mp3 --out stems
```

This writes `stems/song.vocals.wav` and `stems/song.instrumental.wav`. To be asked instead, type `sstem` alone in a
terminal ([guided run](#guided-run)).

## Desktop app

**Stem** is a Windows app for the same job, with no terminal: add songs, pick a model, listen to the stems and export
them. Its installer is on the [release page](https://github.com/ngtongsheng/sstem/releases/latest). It is not signed,
so Windows warns when you start it. [How to install and use Stem](docs/app.md).

![Stem with three songs in the queue and the split settings](docs/images/main-idle.png)

## Install

macOS (Apple silicon) and Linux (x86-64):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/ngtongsheng/sstem/releases/download/v0.2.0/sstem-installer.sh | sh
```

Windows (x86-64), in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/ngtongsheng/sstem/releases/download/v0.2.0/sstem-installer.ps1 | iex"
```

Package managers, not published yet (the owner submits these):

```sh
winget install ngtongsheng.sstem
scoop bucket add sstem https://github.com/ngtongsheng/scoop-bucket
scoop install sstem
brew install ngtongsheng/tap/sstem
yay -S sstem-bin
```

With a current stable Rust toolchain, once sstem is on crates.io (not published yet):

```sh
cargo install sstem
```

The installers put `sstem` in `~/.cargo/bin`. Open a new shell afterwards.

### Requirements

- **Windows:** the Microsoft Visual C++ 2015-2022 x64 redistributable. ONNX Runtime does not load without it, and
  neither the PowerShell installer, the Stem installer nor `cargo install` installs it. Get it from
  <https://aka.ms/vs/17/release/vc_redist.x64.exe>.
- **NVIDIA GPU (Windows, Linux):** a driver that reports CUDA 13.2 or newer (`nvidia-smi` shows the version). No CUDA
  toolkit is needed. With an older driver, sstem runs on the CPU.
- **ffmpeg, only for Opus input and M4A output:** sstem cannot decode Opus or encode AAC by itself. It uses ffmpeg
  on PATH; without one, Windows and Linux download a pinned LGPL build into the cache, and macOS needs
  `brew install ffmpeg`. Links are fetched as AAC (M4A) or MP3 when the site offers either, which YouTube does, so
  only Opus files and links with no such format need ffmpeg to be read. MP3, FLAC, WAV, Ogg Vorbis and M4A files do
  not.

## Platforms

| Platform | `--device auto` uses | Command line status | [Stem app](docs/app.md) |
|---|---|---|---|
| Windows x86-64 | CUDA with an NVIDIA GPU, otherwise CPU | verified with CUDA (RTX 5060 Ti) | yes |
| Linux x86-64 | CUDA with an NVIDIA GPU, otherwise CPU | built by CI, never run on a Linux machine | no |
| macOS, Apple silicon | CoreML, otherwise CPU | verified with CoreML (M1), last run at v0.1.0 | no |

There is no DirectML support: AMD and Intel GPUs on Windows run on the CPU, which is much slower. Intel Macs are not supported.

### Memory on the CPU

Known limit: on the CPU the default `best` model needs about 21 GB of memory, about 14 GB of it in RAM. Without a usable
NVIDIA card use `--preset fast`. Do the same when `auto` falls back to the CPU, since the fallback keeps the model.

| Audio length | `best`: peak memory (in RAM) | `fast`: peak memory (in RAM) |
|---|---|---|
| 30 s | 21.0 GB (13.8 GB) | 2.5 GB (2.5 GB) |
| 68 s | 21.1 GB (13.9 GB) | 2.6 GB (2.5 GB) |
| 243 s | not measured | 2.9 GB (2.7 GB) |

Peak private bytes and peak working set of the `sstem` command with `--device cpu`, on Windows with 32 GB of RAM.
`fast` grows with the length of the audio. macOS, Linux and computers with less RAM were not measured.

## First run

The first run downloads what that machine needs into the cache and checks every model and library against a pinned
SHA-256. Later runs need no network for local files.

| Download | Windows | Linux | macOS |
|---|---|---|---|
| ONNX Runtime with CUDA libraries (NVIDIA) | 1.36 GB, about 1.8 GB on disk | 1.50 GB | |
| ONNX Runtime without CUDA | 83 MB | 11 MB | 37 MB |
| `best` model, GPU / CPU | 458 MB / 914 MB | 458 MB / 914 MB | 458 MB / 914 MB |
| `fast` model, GPU / CPU | 15 MB / 30 MB | 15 MB / 30 MB | 15 MB / 30 MB |
| a [UVR MDX-Net model](#uvr-models), GPU or CPU | 22 to 67 MB | 22 to 67 MB | 22 to 67 MB |
| a [UVR VR model](#vr-architecture-models), GPU or CPU | 18 to 550 MB | 18 to 550 MB | 18 to 550 MB |
| [VR converter](#first-use-conversion), once for all VR models | about 210 MB | not measured | not measured |

A machine gets one of the two ONNX Runtime rows. The first link also downloads yt-dlp and deno. `sstem doctor`
shows the GPU, the device `auto` picks and what is still to be downloaded.

The cache is `%LOCALAPPDATA%\\sstem` on Windows, `~/Library/Caches/sstem` on macOS and `~/.cache/sstem`
(or `$XDG_CACHE_HOME/sstem`) on Linux. Set `SSTEM_CACHE` to move it.

## Use

### Guided run

```sh
sstem
```

With no arguments in a terminal, sstem asks for the input, output folder, format, method, model (type to filter by
name or id), the method's settings, which stems to keep, whether to use the GPU, whether to run only a 30 s sample and a
name to save the settings under. It then prints the same run as a `sstem separate` command and runs it, with
progress bars. It remembers the last input and output folders: a bare file name is also looked up in the first, and the
second is the default output folder. Esc or Ctrl-C at a question runs nothing
and exits 130. Without a terminal, or with `--json`, bare `sstem` asks nothing and exits 2.

### Saved settings

```sh
sstem separate song.mp3 --model UVR_MDXNET_KARA_2 --stems instrumental --out stems --save-as kara
sstem separate other.mp3 --settings kara
```

- `--save-as <NAME>` saves the output folder, format, preset or model, stems, overlap, denoise, window, aggression,
  tta, post-process, `--no-normalize`, device and precision, then runs. A name that exists is replaced. Inputs, `--sample`, `--force`, `--max-memory` and `--yt-dlp` are not saved.
- `--settings <NAME>` applies them. A flag on the command line wins; `--model` or `--preset` also drops the saved stems
  and method settings (overlap, denoise, window, aggression, tta, post-process). A saved denoise, tta or post-process
  cannot be switched off by a flag. An unknown name exits 2.
- Saved settings and the guided run's folders are in `settings.json`, in `%APPDATA%\sstem` on Windows,
  `~/Library/Application Support/sstem` on macOS and `~/.config/sstem` (or `$XDG_CONFIG_HOME/sstem`) on
  Linux. Set `SSTEM_CONFIG` to use another folder. Only `--save-as` and the guided run write it, and `cache clear` does not touch it.

### Commands

```sh
sstem separate song.mp3 --out stems
sstem separate "album/*.flac" --out stems
sstem separate "https://www.youtube.com/watch?v=jNQXAC9IVRw" --out stems
sstem separate song.mp3 --preset fast --out stems
sstem separate song.mp3 --stems instrumental --format flac --out stems
sstem separate song.mp3 --format mp3 --out stems
sstem separate song.mp3 --model UVR-MDX-NET-Voc_FT --sample --out stems
sstem separate song.mp3 --model 6_HP-Karaoke-UVR --out stems
sstem doctor
sstem models list
sstem models list --all
sstem models pull fast
sstem models rm mdx-kuielab-a-vocals
sstem cache dir
sstem cache clear
```

- Quote globs; sstem expands them itself and loads the model once for the whole batch.
- `-` reads audio from stdin and names the outputs `stdin.*`.
- Output is 44.1 kHz stereo, as 32-bit float WAV, 24-bit FLAC, 320 kbps CBR MP3 or 256 kbps AAC-LC M4A (`--format`). Stems are scaled down to a peak of 0.9 unless `--no-normalize` keeps the input's level; FLAC and M4A can clip above 1.0 then.
- `--sample` separates only 30 s from the middle of the track, to try a model or setting quickly. Outputs are named
  `<name>.sample.<stem>.<ext>` and do not replace the full track's.
- A `<name>.sstem.json` file is written beside the stems. Running the same command again returns at once;
  `--force` separates again.
- `--device` and `--precision` pin what `auto` would choose. A forced device never falls back.
- `cache clear` deletes everything downloaded, without asking.
- `models pull` also fetches the runtime for that machine: the device libraries, and ffmpeg when PATH has none.

### `separate` flags

| Flag | Default | Meaning |
|---|---|---|
| `--preset <PRESET>` | `best` | preset (`best`, `fast`) or model id |
| `--model <ID>` | | model id from `models list`, instead of a preset |
| `--stems <STEMS>` | all | stems to keep, comma-separated |
| `--overlap <FRACTION>` | the model's own | 0 to 0.99; MDX-Net models only |
| `--denoise` | off | MDX-Net models only |
| `--window <FRAMES>` | 320 | 320, 512 or 1024; [VR models](#vr-architecture-models) only |
| `--aggression <N>` | 5 | -100 to 100; VR models only |
| `--tta` | off | VR models only |
| `--post-process` | off | VR models only |
| `--no-normalize` | off | keep the stems at the input's level instead of a peak of 0.9 |
| `--sample` | off | 30 s from the middle of the track |
| `--out <OUT>` | current directory | output directory |
| `--format <FORMAT>` | `wav` | `wav`, `flac`, `mp3` or `m4a` |
| `--device <DEVICE>` | `auto` | `auto`, `cuda`, `coreml` or `cpu` |
| `--precision <PRECISION>` | `auto` | `auto`, `fp32` or `fp16` |
| `--settings <NAME>` | | apply [saved settings](#saved-settings) |
| `--save-as <NAME>` | | save this run's settings |
| `--force` | off | separate again even when matching outputs exist |
| `--max-memory <MIB>` | free GPU memory | cap on GPU memory to plan batches for |
| `--yt-dlp <PATH>` | the managed one | yt-dlp to use for URLs |
| `--json` | off on a terminal, on otherwise | one JSON object on stdout, NDJSON events on stderr |

## Presets

| Preset | Model | Vocals SDR | Instrumental SDR | Model download (GPU) |
|---|---|---|---|---|
| `best` (default) | Mel-Band Roformer (`mel-roformer-vocals`) | 11.60 dB | 16.22 dB | 458 MB |
| `fast` | MDX-Net (`mdx-kuielab-a-vocals`) | 8.88 dB | 14.40 dB | 15 MB |

SDR is the median uSDR over the 50 tracks of the MUSDB18-HQ test set, fp16 on CUDA; higher is better. Method and full
numbers: [`docs/models.md`](docs/models.md#quality).

On an RTX 5060 Ti 16 GB, `best` separated a 68 s clip in 6.5 s, model load included, with everything already
downloaded. It used about 6.4 GB of GPU memory per chunk; `fast` used about 1.3 GB. Use `fast` on a small card.

## UVR models

Besides the two presets, sstem runs 56 models from the public download list of
[Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) (UVR): 30 MDX-Net and 26
[VR Architecture](#vr-architecture-models).

```sh
sstem models list
sstem separate song.mp3 --model UVR-MDX-NET-Voc_FT --out stems
sstem separate song.mp3 --model Reverb_HQ_By_FoxJoy --stems no_reverb --overlap 0.5 --denoise --out stems
```

- `--model` takes an id from `models list` and cannot be combined with `--preset`.
- Each model has two stems, for example `vocals` and `instrumental`, or `drums` and `no_drums`. `models list` shows
  them. The first is the model's own stem; the other is what is left of the mix.
- `--overlap <fraction>` (0 to 0.99, default 0.25) sets how much neighbouring chunks overlap; more is slower.
  `--denoise` also runs the model on the inverted signal and averages, at twice the model time. Both work with MDX-Net
  models only, so not with `best`.
- Models are fp32 only, downloaded from UVR's GitHub release on first use and checked against a pinned SHA-256.
  MDX-Net models are 22 to 67 MB and use about 0.8 to 4.6 GB of GPU memory per chunk.
- All 56 match [audio-separator](https://github.com/nomadkaraoke/python-audio-separator) 0.49.1 to at least 40 dB SNR
  on the test clip. That checks that sstem runs them correctly, not how well they separate.
- `models list --all` also lists the other public UVR models, which sstem cannot run yet. `MGM_HIGHEND_v4` is one:
  its checkpoint is in a pre-1.6 PyTorch format that cannot be loaded safely.

sstem is not affiliated with or endorsed by UVR. See [licences](#model-licences-and-attribution) before you use
these models.

### VR Architecture models

```sh
sstem separate song.mp3 --model 6_HP-Karaoke-UVR --out stems
sstem separate song.mp3 --model UVR-DeNoise-Lite --stems no_noise --window 512 --out stems
sstem separate song.mp3 --model UVR-De-Echo-Normal --stems no_echo --aggression 10 --tta --post-process --sample --out stems
```

| For | Model ids | Stems |
|---|---|---|
| Vocals and instrumental | `1_HP-UVR` to `4_HP-Vocal-UVR`, `7_HP2-UVR` to `16_SP-UVR-MID-44100-2`, `MGM_*` | `vocals`, `instrumental` |
| Karaoke | `5_HP-Karaoke-UVR`, `6_HP-Karaoke-UVR` | `instrumental`, `vocals` |
| Echo and reverb removal | `UVR-De-Echo-Normal`, `UVR-De-Echo-Aggressive`, `UVR-DeEcho-DeReverb` | `no_echo` or `no_reverb`, and the removed part |
| Noise removal | `UVR-DeNoise`, `UVR-DeNoise-Lite` | `no_noise`, `noise` |
| Woodwinds | `17_HP-Wind_Inst-UVR` | `woodwinds`, `no_woodwinds` |
| Backing vocals | `UVR-BVE-4B_SN-44100-1` | `vocals`, `instrumental` |

These flags work with VR models only; with another model they exit 2.

| Flag | Values | Default | What it does |
|---|---|---|---|
| `--window <FRAMES>` | 320, 512, 1024 | 320 | frames the network sees at once; smaller is slower |
| `--aggression <N>` | -100 to 100 | 5 | how strongly the model's own stem is extracted |
| `--tta` | on or off | off | averages with a second pass over shifted windows, at twice the model time |
| `--post-process` | on or off | off | gives long passages that belong wholly to the model's own stem to it without leftovers |

VR checkpoints are 18 to 550 MB and use about 1.1 to 9.2 GB of GPU memory per chunk at window 320; larger windows use
more. sstem sizes its batches from free GPU memory.

#### First-use conversion

UVR publishes VR models as PyTorch `.pth` files, and sstem runs ONNX. So the first `separate` or `models pull` of a
VR model converts it on your machine:

1. Once for all VR models, sstem downloads [uv](https://github.com/astral-sh/uv) (pinned and checked against its
   SHA-256), which fetches Python 3.12, CPU [PyTorch](https://pytorch.org) and ONNX into the cache, with the packages
   checked against a committed lock file. About 210 MB to download and 850 MB on disk (measured on Windows). Your own
   Python, if any, is not used or changed.
2. It downloads the `.pth`, checks its SHA-256, converts it on the CPU (loading with `weights_only=True`) and deletes
   the `.pth`. The ONNX file is about the same size.

On the Windows desktop used for verification, the first pull of `UVR-DeNoise-Lite` into an empty cache took 40 to 60 s,
downloads included; yours depends on the connection and the model. Later runs use the ONNX file and need no Python. An
update of sstem that changes the converter downloads and converts a model again. The conversion has been run on
Windows only.

`sstem models rm <id>` removes one converted model. `sstem cache clear` removes everything, converter included.
A build without the `managed-tools` feature takes `uv` from PATH.

## YouTube and other links

sstem has no media download code of its own. It runs [yt-dlp](https://github.com/yt-dlp/yt-dlp), with
[deno](https://deno.com) as its JavaScript runtime, and reads the audio from its output. Both are downloaded and
verified on the first link; yt-dlp's checksum file must carry a valid signature from the yt-dlp release key. When
extraction fails or the site answers 403, yt-dlp is updated once and the link retried. `--yt-dlp <path>` uses your own
copy instead.

## For agents

[`skills/sstem/SKILL.md`](skills/sstem/SKILL.md) is a ready-made agent skill: commands, output parsing, exit
codes and retry rules. In short:

```sh
sstem --json separate song.mp3 --out stems
sstem describe
```

- `--json` (or a non-TTY stream) gives one JSON object on stdout and NDJSON events on stderr.
- Exit codes are stable and typed; `describe` prints them with the JSON Schema of every output.
- Reruns are idempotent: finished inputs come back with `"cached": true`.
- Concurrent runs queue for the device instead of running out of memory.

## Model licences and attribution

### Preset models

The two preset models, and only those, are MIT licensed. They are downloaded from
[ngtongsheng/riff-stem-models](https://huggingface.co/ngtongsheng/riff-stem-models) on first use.

- `mel-roformer-vocals`: Mel-Band Roformer vocal model by Kimberley Jensen,
  [KimberleyJSN/melbandroformer](https://huggingface.co/KimberleyJSN/melbandroformer).
- `mdx-kuielab-a-vocals`: KUIELab-MDX-Net by Minseok Kim, Woosung Choi, Jaehwa Chung, Daewon Lee and Soonyoung Jung,
  [kuielab/mdx-net-submission](https://github.com/kuielab/mdx-net-submission), Copyright (c) 2021 AIcrowd.

The licence evidence for each is in [`docs/models.md`](docs/models.md).

### UVR models

UVR's model files have no declared licence: UVR's MIT licence covers its code, not the models. sstem shows them as
`unknown`, downloads them from UVR's own release and never bundles or re-hosts them. Whether your use is allowed is for
you to check with each model's author.

Thanks to [Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) and its developers,
[Anjok07](https://github.com/Anjok07) and [aufr33](https://github.com/aufr33), and to the model authors:

- `UVR-*` and `UVR_*` MDX-Net models: the UVR developers. The Crowd HQ model is by aufr33.
- `Kim_*`: [Kimberley Jensen](https://github.com/KimberleyJensen).
- `Reverb_HQ_By_FoxJoy`: FoxJoy.
- `kuielab_*`: [KUIELab](https://github.com/kuielab/mdx-net-submission) and Woosung Choi, who also developed MDX-Net.
- `UVR-De-Echo-*`, `UVR-DeEcho-DeReverb` and `UVR-DeNoise*`: FoxJoy, as UVR's download list names them.
- The other VR Architecture models: the UVR developers and their contributors. UVR's lists name no author per model.

### VR network, audio-separator, uv and PyTorch

- The VR network is [vocal-remover](https://github.com/tsurumeso/vocal-remover) by tsurumeso (MIT), as adapted in UVR
  (MIT). The converter carries unmodified copies of UVR's network files with both licence texts in
  [`converter/NOTICES`](crates/sstem-runtime/converter/NOTICES).
- The VR signal processing is a Rust port of the maths in
  [audio-separator](https://github.com/nomadkaraoke/python-audio-separator), Copyright (c) 2023 karaokenerds, MIT:
  [`sstem-dsp/NOTICES`](crates/sstem-dsp/NOTICES).
- [uv](https://github.com/astral-sh/uv) by Astral and [PyTorch](https://pytorch.org) run the conversion. sstem
  downloads them and does not redistribute them.

### MP3 encoder (LAME)

MP3 output uses [LAME](https://lame.sourceforge.io), Copyright (c) 1999 Mark Taylor and others, licensed under the
GNU Library General Public License, version 2 or later, through the Rust crates
[mp3lame-encoder](https://github.com/DoumanAsh/mp3lame-encoder) and
[mp3lame-sys](https://github.com/DoumanAsh/mp3lame-sys), both
[LGPL-3.0](https://www.gnu.org/licenses/lgpl-3.0.html). sstem binaries link LAME statically. Its source is in the
`mp3lame-sys` crate on crates.io; to use a modified LAME, build sstem from source with a `[patch.crates-io]`
entry for `mp3lame-sys`.

### Other downloads

ONNX Runtime, the NVIDIA libraries, yt-dlp, deno, uv, Python, PyTorch and ONNX are downloaded from their publishers and
keep their own licences.

## Development

Build from source:

```sh
cargo build --release -p sstem
target/release/sstem doctor
```

`bash scripts/check.sh` runs all checks. [CONTRIBUTING.md](CONTRIBUTING.md) says how to send a change, and
[`docs/architecture.md`](docs/architecture.md) explains how the code is laid out.

## Licence

sstem is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice. Model weights and the
LAME library carry their own licences, listed above.
