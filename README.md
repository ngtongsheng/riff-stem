# riff-stem

Split a song into vocals and instrumental with one command. riff-stem is a command-line tool written in Rust, built to
be called by scripts and coding agents as much as by people. It takes audio files, globs, links (YouTube and other
sites yt-dlp supports) or stdin, and downloads the models, GPU libraries, yt-dlp and deno it needs on first use.

```sh
riff-stem separate song.mp3 --out stems
```

This writes `stems/song.vocals.wav` and `stems/song.instrumental.wav`.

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

A machine gets one of the two ONNX Runtime rows. The first link also downloads yt-dlp and deno. `riff-stem doctor`
shows the GPU, the device `auto` picks and what is still to be downloaded.

The cache is `%LOCALAPPDATA%\\riff-stem` on Windows, `~/Library/Caches/riff-stem` on macOS and `~/.cache/riff-stem`
(or `$XDG_CACHE_HOME/riff-stem`) on Linux. Set `RIFF_STEM_CACHE` to move it.

## Use

```sh
riff-stem separate song.mp3 --out stems
riff-stem separate "album/*.flac" --out stems
riff-stem separate "https://www.youtube.com/watch?v=jNQXAC9IVRw" --out stems
riff-stem separate song.mp3 --preset fast --out stems
riff-stem separate song.mp3 --stems instrumental --format flac --out stems
riff-stem doctor
riff-stem models list
riff-stem models pull fast
riff-stem models rm mdx-kuielab-a-vocals
riff-stem cache dir
riff-stem cache clear
```

- Quote globs; riff-stem expands them itself and loads the model once for the whole batch.
- `-` reads audio from stdin and names the outputs `stdin.*`.
- Output is 44.1 kHz stereo, as 32-bit float WAV or 24-bit FLAC.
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

Both models are MIT licensed. They are downloaded from
[ngtongsheng/riff-stem-models](https://huggingface.co/ngtongsheng/riff-stem-models) on first use.

- `mel-roformer-vocals`: Mel-Band Roformer vocal model by Kimberley Jensen,
  [KimberleyJSN/melbandroformer](https://huggingface.co/KimberleyJSN/melbandroformer).
- `mdx-kuielab-a-vocals`: KUIELab-MDX-Net by Minseok Kim, Woosung Choi, Jaehwa Chung, Daewon Lee and Soonyoung Jung,
  [kuielab/mdx-net-submission](https://github.com/kuielab/mdx-net-submission), Copyright (c) 2021 AIcrowd.

The licence evidence for each is in [`docs/models.md`](docs/models.md). ONNX Runtime, the NVIDIA libraries, yt-dlp and
deno are downloaded from their publishers and keep their own licences.

## Build from source

```sh
cargo build --release -p riff-stem
target/release/riff-stem doctor
```

[`docs/architecture.md`](docs/architecture.md) explains how the code is laid out.

## Licence

riff-stem is licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your choice. Model weights carry
their own licences, listed above.
