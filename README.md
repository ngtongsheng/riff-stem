# riff-stem

Split a song into vocals and instrumental with one command. riff-stem is a command-line tool written in Rust, built to
be called by scripts and coding agents as much as by people. It takes audio files, globs, links (YouTube and other
sites yt-dlp supports) or stdin, and downloads the models, GPU libraries, yt-dlp and deno it needs on first use.

```sh
riff-stem separate song.mp3 --out stems
```

This writes `stems/song.vocals.wav` and `stems/song.instrumental.wav`. To be asked instead, type `riff-stem` alone in a
terminal ([guided run](#guided-run)).

## Install

macOS (Apple silicon) and Linux (x86-64):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/ngtongsheng/riff-stem/releases/download/v0.1.0/riff-stem-installer.sh | sh
```

Windows (x86-64), in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/ngtongsheng/riff-stem/releases/download/v0.1.0/riff-stem-installer.ps1 | iex"
```

With a current stable Rust toolchain:

```sh
cargo install riff-stem
```

The installers put `riff-stem` in `~/.cargo/bin`. Open a new shell afterwards.

### Requirements

- **Windows:** the Microsoft Visual C++ 2015-2022 x64 redistributable. ONNX Runtime does not load without it, and
  neither the PowerShell installer nor `cargo install` installs it. Get it from
  <https://aka.ms/vs/17/release/vc_redist.x64.exe>.
- **NVIDIA GPU (Windows, Linux):** a driver that reports CUDA 13.2 or newer (`nvidia-smi` shows the version). No CUDA
  toolkit is needed. With an older driver, riff-stem runs on the CPU.
- **ffmpeg on PATH, only for Opus:** riff-stem cannot decode Opus by itself. Links are fetched as AAC (M4A) or MP3
  when the site offers either, which YouTube does, so only Opus files and links with no such format need ffmpeg. MP3,
  FLAC, WAV, Ogg Vorbis and M4A files do not need it.

## Platforms

| Platform | `--device auto` uses | Status |
|---|---|---|
| Windows x86-64 | CUDA with an NVIDIA GPU, otherwise CPU | verified with CUDA (RTX 5060 Ti) |
| Linux x86-64 | CUDA with an NVIDIA GPU, otherwise CPU | CUDA not verified yet |
| macOS, Apple silicon | CoreML, otherwise CPU | CoreML not verified yet |

v0.1 has no DirectML: AMD and Intel GPUs on Windows run on the CPU, which is much slower. Intel Macs are not supported.

## First run

The first run downloads what that machine needs into the cache and checks every model and library against a pinned
SHA-256. Later runs need no network for local files.

| Download | Windows | Linux | macOS |
|---|---|---|---|
| ONNX Runtime with CUDA libraries (NVIDIA) | 1.36 GB, about 1.8 GB on disk | 1.50 GB | |
| ONNX Runtime without CUDA | 83 MB | 11 MB | 37 MB |
| `best` model, GPU / CPU | 458 MB / 914 MB | 458 MB / 914 MB | 458 MB / 914 MB |
| `fast` model, GPU / CPU | 15 MB / 30 MB | 15 MB / 30 MB | 15 MB / 30 MB |
| a [UVR model](#uvr-models), GPU or CPU | 22 to 67 MB | 22 to 67 MB | 22 to 67 MB |

A machine gets one of the two ONNX Runtime rows. The first link also downloads yt-dlp and deno. `riff-stem doctor`
shows the GPU, the device `auto` picks and what is still to be downloaded.

The cache is `%LOCALAPPDATA%\\riff-stem` on Windows, `~/Library/Caches/riff-stem` on macOS and `~/.cache/riff-stem`
(or `$XDG_CACHE_HOME/riff-stem`) on Linux. Set `RIFF_STEM_CACHE` to move it.

## Use

### Guided run

```sh
riff-stem
```

With no arguments in a terminal, riff-stem asks for the input, output folder, format, method, model (type to filter by
name or id), the method's settings, which stems to keep, whether to use the GPU, whether to run only a 30 s sample and a
name to save the settings under. It then prints the same run as a `riff-stem separate` command and runs it, with
progress bars. It remembers the last input and output folders: a bare file name is also looked up in the first, and the
second is the default output folder. Esc or Ctrl-C at a question runs nothing
and exits 130. Without a terminal, or with `--json`, bare `riff-stem` asks nothing and exits 2.

### Saved settings

```sh
riff-stem separate song.mp3 --model UVR_MDXNET_KARA_2 --stems instrumental --out stems --save-as kara
riff-stem separate other.mp3 --settings kara
```

- `--save-as <NAME>` saves the output folder, format, preset or model, stems, overlap, denoise, device and precision,
  then runs. A name that exists is replaced. Inputs, `--sample`, `--force`, `--max-memory` and `--yt-dlp` are not saved.
- `--settings <NAME>` applies them. A flag on the command line wins; `--model` or `--preset` also drops the saved stems,
  overlap and denoise. A saved denoise cannot be switched off by a flag. An unknown name exits 2.
- Saved settings and the guided run's folders are in `settings.json`, in `%APPDATA%\riff-stem` on Windows,
  `~/Library/Application Support/riff-stem` on macOS and `~/.config/riff-stem` (or `$XDG_CONFIG_HOME/riff-stem`) on
  Linux. Set `RIFF_STEM_CONFIG` to use another folder. Only `--save-as` and the guided run write it, and `cache clear` does not touch it.

### Commands

```sh
riff-stem separate song.mp3 --out stems
riff-stem separate "album/*.flac" --out stems
riff-stem separate "https://www.youtube.com/watch?v=jNQXAC9IVRw" --out stems
riff-stem separate song.mp3 --preset fast --out stems
riff-stem separate song.mp3 --stems instrumental --format flac --out stems
riff-stem separate song.mp3 --format mp3 --out stems
riff-stem separate song.mp3 --model UVR-MDX-NET-Voc_FT --sample --out stems
riff-stem doctor
riff-stem models list
riff-stem models list --all
riff-stem models pull fast
riff-stem models rm mdx-kuielab-a-vocals
riff-stem cache dir
riff-stem cache clear
```

- Quote globs; riff-stem expands them itself and loads the model once for the whole batch.
- `-` reads audio from stdin and names the outputs `stdin.*`.
- Output is 44.1 kHz stereo, as 32-bit float WAV, 24-bit FLAC or 320 kbps CBR MP3 (`--format`).
- `--sample` separates only 30 s from the middle of the track, to try a model or setting quickly. Outputs are named
  `<name>.sample.<stem>.<ext>` and do not replace the full track's.
- A `<name>.riff-stem.json` file is written beside the stems. Running the same command again returns at once;
  `--force` separates again.
- `--device` and `--precision` pin what `auto` would choose. A forced device never falls back.
- `cache clear` deletes everything downloaded, without asking.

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

Besides the two presets, riff-stem runs the 30 MDX-Net models in the public download list of
[Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) (UVR):

```sh
riff-stem models list
riff-stem separate song.mp3 --model UVR-MDX-NET-Voc_FT --out stems
riff-stem separate song.mp3 --model Reverb_HQ_By_FoxJoy --stems no_reverb --overlap 0.5 --denoise --out stems
```

- `--model` takes an id from `models list` and cannot be combined with `--preset`.
- Each model has two stems, for example `vocals` and `instrumental`, or `drums` and `no_drums`. `models list` shows
  them.
- `--overlap <fraction>` (0 to 0.99, default 0.25) sets how much neighbouring chunks overlap; more is slower.
  `--denoise` also runs the model on the inverted signal and averages, at twice the model time. Both work with MDX-Net
  models only, so not with `best`.
- Models are 22 to 67 MB, fp32 only, downloaded from UVR's GitHub release on first use and checked against a pinned
  SHA-256. They use about 0.8 to 4.6 GB of GPU memory per chunk.
- All 30 match [audio-separator](https://github.com/nomadkaraoke/python-audio-separator) 0.49.1 to at least 40 dB SNR
  on the test clip. That checks that riff-stem runs them correctly, not how well they separate.
- `models list --all` also lists the other public UVR models, which riff-stem cannot run yet.

riff-stem is not affiliated with or endorsed by UVR. See [licences](#model-licences-and-attribution) before you use
these models.

## YouTube and other links

riff-stem has no media download code of its own. It runs [yt-dlp](https://github.com/yt-dlp/yt-dlp), with
[deno](https://deno.com) as its JavaScript runtime, and reads the audio from its output. Both are downloaded and
verified on the first link; yt-dlp's checksum file must carry a valid signature from the yt-dlp release key. When
extraction fails or the site answers 403, yt-dlp is updated once and the link retried. `--yt-dlp <path>` uses your own
copy instead.

## For agents

[`skills/riff-stem/SKILL.md`](skills/riff-stem/SKILL.md) is a ready-made agent skill: commands, output parsing, exit
codes and retry rules. In short:

```sh
riff-stem --json separate song.mp3 --out stems
riff-stem describe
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

UVR's model files have no declared licence: UVR's MIT licence covers its code, not the models. riff-stem shows them as
`unknown`, downloads them from UVR's own release and never bundles or re-hosts them. Whether your use is allowed is for
you to check with each model's author.

Thanks to [Ultimate Vocal Remover](https://github.com/Anjok07/ultimatevocalremovergui) and its developers,
[Anjok07](https://github.com/Anjok07) and [aufr33](https://github.com/aufr33), and to the model authors:

- `UVR-*` and `UVR_*`: the UVR developers. The Crowd HQ model is by aufr33.
- `Kim_*`: [Kimberley Jensen](https://github.com/KimberleyJensen).
- `Reverb_HQ_By_FoxJoy`: FoxJoy.
- `kuielab_*`: [KUIELab](https://github.com/kuielab/mdx-net-submission) and Woosung Choi, who also developed MDX-Net.

### MP3 encoder (LAME)

MP3 output uses [LAME](https://lame.sourceforge.io), Copyright (c) 1999 Mark Taylor and others, licensed under the
GNU Library General Public License, version 2 or later, through the Rust crates
[mp3lame-encoder](https://github.com/DoumanAsh/mp3lame-encoder) and
[mp3lame-sys](https://github.com/DoumanAsh/mp3lame-sys), both
[LGPL-3.0](https://www.gnu.org/licenses/lgpl-3.0.html). riff-stem binaries link LAME statically. Its source is in the
`mp3lame-sys` crate on crates.io; to use a modified LAME, build riff-stem from source with a `[patch.crates-io]`
entry for `mp3lame-sys`.

### Other downloads

ONNX Runtime, the NVIDIA libraries, yt-dlp and deno are downloaded from their publishers and keep their own licences.

## Build from source

```sh
cargo build --release -p riff-stem
target/release/riff-stem doctor
```

[`docs/architecture.md`](docs/architecture.md) explains how the code is laid out.

## Licence

riff-stem is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice. Model weights and the
LAME library carry their own licences, listed above.
