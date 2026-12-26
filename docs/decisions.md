# Decisions

Behaviour decisions made during implementation. Tags such as P7, D5 or L3 #03 name the plan item or task they came from.

## 2026-12-16 · L1 #06 · CUDA arena grows only as requested

CUDA EP uses `arena_extend_strategy = kSameAsRequested`, hard-coded in `sstem-engine`. The default power-of-two growth took 14.7 GB on a 16 GB card and the Windows driver paged VRAM (warm 16.4 s vs 6.6 s).

Why: The default growth filled the 16 GB card and made warm runs more than twice as slow.

## 2026-12-16 · L1 #06 · fp16 is the GPU default

fp16 is the GPU default (P7): SDR change vs fp32 is -0.008 dB vocals and +0.003 dB instrumental. fp32 stays the parity and golden reference.

Why: fp16 loses almost nothing in quality against fp32.

## 2026-12-16 · L1 #06 · Short input is padded to one chunk

Input shorter than one chunk is zero-padded to a full chunk and the output trimmed: the fixed-shape graph (D5) cannot take audio-separator's short chunk.

Why: The fixed-shape graph cannot take a short chunk.

## 2026-12-16 · L3 #03 · ONNX Runtime comes from Microsoft's release

D4 revised: the managed ONNX Runtime is Microsoft's GitHub release v1.31.0 (sha256 from the release's asset digests), not pyke's archives: pyke ships `onnxruntime.lib` as a 383 MB static library with no `onnxruntime.dll`, so `load-dynamic` has nothing to load. Sets: win-x64 CPU and gpu_cuda13, linux-x64 CPU and gpu_cuda13, osx-arm64 (CPU + CoreML). Only `lib/` libraries are unpacked (dylib + `providers_shared` + `providers_cuda`); the CUDA set's library also carries the CPU provider (D5).

Why: pyke ships only a static library, which `load-dynamic` cannot load.

## 2026-12-16 · L3 #03 · No DirectML in `auto` for v0.1

P11 narrowed for v0.1: `auto` is CUDA > CoreML (macOS) > CPU. No official DirectML build exists past 1.24.4 (NuGet and PyPI), and ort rc.15 needs API 31. `Device::DirectMl` stays in the engine and reports the provider as unavailable. Backlog item added.

Why: No official DirectML build is new enough for the `ort` version in use.

## 2026-12-16 · L3 #03 · Linux CUDA set adds cuRAND, and two libraries load first

D6 extended: the Linux CUDA table adds `nvidia-curand` 10.4.5.76, because ort's Linux `CUDA_DYLIBS` lists `libcurand.so.10`. Windows does not need it. The engine loads nvJitLink and NVRTC (plus NVRTC builtins) before ort's lists (`CudaDirs::preload`): cuFFT links nvJitLink. All libraries load by full path; nothing is added to `PATH`.

Why: `ort` on Linux lists cuRAND as a CUDA library, and cuFFT links nvJitLink.

## 2026-12-16 · L3 #03 · Download sizes per platform

Download sizes (`ort_lib::plan`). Windows: base 82,887,349 B; CUDA set 309,484,217 B ORT + 1,052,074,936 B wheels = 1,361,559,153 B (about 1.27 GiB). Linux: base 11,408,003 B; CUDA set 244,574,938 B + 1,251,844,129 B = 1,496,419,067 B. macOS: 36,549,009 B. Measured on disk on Windows after unpacking: base 17.3 MB, CUDA ORT 214.6 MB, CUDA libraries 1.57 GB (19 files); archives are deleted after unpacking.

Why: The sizes are shown before anything is fetched.

## 2026-12-16 · L3 #03 · `flate2` unpacks the `.tgz` archives

`flate2` added (D2 names `lzma-rust2` for pyke archives; Microsoft's Linux and macOS archives are `.tgz`). `zip` already depends on it; `lzma-rust2` is no longer needed.

Why: Microsoft's Linux and macOS archives are `.tgz`, and `zip` already depends on `flate2`.

## 2026-12-16 · L3 #03 · CUDA parity tests live in the runtime crate

Real-model CUDA parity tests moved from `sstem-engine` to `sstem-runtime/tests/managed_cuda.rs`, because only the runtime can provide the CUDA libraries. The engine's DirectML ignored test was removed (no DirectML provider in the managed builds).

Why: Only the runtime can provide the CUDA libraries.

## 2026-12-16 · L3 #06 · yt-dlp signing key is embedded

yt-dlp signing key (`crates/sstem-runtime/keys/yt-dlp.asc`, from `public.key` in the yt-dlp repo): fingerprint `AC0C BBE6 848D 6A87 3464  AF4E 57CF 6593 3B5A 7581` (Simon Sawicki, RSA 4096). `SHA2-256SUMS.sig` is a binary detached signature made by the primary key; `pgp` 0.22.1 verifies it. A test checks the embedded key against a real release's checksum file and signature (`tests/fixtures`, yt-dlp 2026.12.12).

Why: yt-dlp changes too often to pin a hash, so only its signature can verify it.

## 2026-12-16 · L3 #06 · deno is pinned by version and hash

deno is pinned to v2.9.9 (latest stable at execution time); sha256 from the release's `.sha256sum` files (win-x64 `efdeb5d7...`, linux-x64 `96d071a7...`, macos-arm64 `09a92f9c...`). yt-dlp and deno managed builds exist for win-x64, linux-x64, macos-arm64 only; elsewhere `Unsupported` (use `--yt-dlp` or `--no-default-features`).

Why: deno publishes no signature, so its hash is pinned.

## 2026-12-16 · L3 #06 · `--yt-dlp` turns off all managed downloads

`--yt-dlp <path>` opts out of every managed download, deno included: yt-dlp then finds deno on PATH. Managed mode passes `--js-runtimes deno:<path>`.

Why: not recorded

## 2026-12-16 · L3 #06 · Metadata comes from `--print`

Metadata comes from `--print "%(duration|)s %(title)s"`, not `-J`: `serde_json` is not in D2 and two fields do not need a JSON parser. `SourceMeta.duration` is `Option<f64>` seconds (live streams have none).

Why: Two fields do not need a JSON parser.

## 2026-12-16 · L3 #06 · Retry once after updating yt-dlp

Retry policy: only stderr containing `HTTP Error 403`, `Unable to extract` or `extraction failed` updates yt-dlp (verified, never `-U`) and retries once; every other failure is a `Source` error at once. The stream's first read is awaited before `open` returns, so a 403 on the media URL (not only on extraction) is retried too. A stream that dies later ends in a read error at EOF.

Why: yt-dlp breaks often, and an update fixes only extraction failures.

## 2026-12-16 · L3 #06 · yt-dlp download size comes from a HEAD request

yt-dlp's size for `download()` comes from a HEAD request on the asset (`download` needs size up front, and `SHA2-256SUMS` has hashes only). `rand` 0.8 is a dev-dependency: `pgp` 0.22 signs with rand 0.8 RNGs and the tests sign with a throwaway key. `pgp` is used with `default-features = false` (no bzip2).

Why: `download` needs the size up front and the checksum file has hashes only.

## 2026-12-16 · L3 #06 · `fake-yt-dlp` is a bin target

`fake-yt-dlp` is a bin target of `sstem-runtime` (`tests/support/fake-yt-dlp.rs`) so cargo builds it before tests; an example was not rebuilt by `cargo test`.

Why: `cargo test` did not rebuild it as an example.

## 2026-12-16 · L3 #05 · Minimum driver for CUDA

Minimum driver: CUDA usable iff `nvidia-smi` reports CUDA >= 13.2 (P10, from L1's ort prebuilt requirement). Evidence on the RTX 5060 Ti desktop: driver 621.40 reports CUDA 13.5 and the managed CUDA 13.5 libraries run the tiny model (`tests/load.rs` ignored test, batch 2 at 14,312 MiB free). R620+ drivers print `KMD Version` and `CUDA UMD Version: 13.5` in the header instead of `Driver Version` / `CUDA Version`; the parser reads both labels and takes the driver version from the CSV query. A 12.x driver is unusable with "update the driver" in the reason.

Why: The prebuilt ONNX Runtime requires CUDA 13.2.

## 2026-12-16 · L3 #05 · CUDA is tried only when `nvidia-smi` allows it

`runtime::load` tries CUDA only after `nvidia-smi` says it is usable, so a machine without a driver never downloads the 1.3 GB CUDA set; the reason still goes out as a `Fallback` event. Model download, disk and lock errors stop the load (they are not device failures); library, provider and session errors fall back, or become `DeviceForced` for a forced device.

Why: A machine without a driver must not download the 1.3 GB CUDA set.

## 2026-12-16 · L3 #05 · Precision choice and fallback

Precision: an explicit precision the model lacks is `Input`; the device default (fp16 GPU, fp32 CPU) falls back to whatever file the model has. A CUDA-to-CPU fallback with the default therefore pulls the fp32 file too.

Why: not recorded

## 2026-12-16 · L3 #05 · Batch size uses free VRAM at load start

Batch uses GPU 0's free VRAM from the `nvidia-smi` run at load start, not after waiting for the device lock; behind another job that is low and gives batch 1 (safe, slower). Multi-GPU: CUDA runs on GPU 0.

Why: A figure that is too low only makes the run slower, never unsafe.

## 2026-12-16 · L3 #05 · One lock per device, CPU included

Lock key per device is its lowercase name (`cuda`, `cpu`, `coreml`); the CPU is locked too. `probe` counts the missing libraries for `auto`'s first usable device plus the `best` preset model at that device's default precision.

Why: Several callers at once queue for a device instead of competing for it.

## 2026-12-16 · L4 #04 · Channel rule and output formats

Channel rule (D3): mono is duplicated to both channels; more than two channels keep the first two planes symphonia reports (front left and right for positioned layouts). The ffmpeg fallback uses `-ac 2`, so ffmpeg downmixes instead. Output formats (D5): WAV is 32-bit float, FLAC is 24-bit integer scaled by 2^23 with clamping, both stereo 44.1 kHz.

Why: Stereo matches the reference, and 32-bit float WAV avoids clipping and dither choices.

## 2026-12-16 · L4 #04 · Resampling with a padded rubato sinc

Resampling: rubato `Async` sinc (length 256, BlackmanHarris2, cubic, oversampling 256). rubato's `process_all` drops floor(128 x ratio) output frames but the real delay is 128 x ratio - 1, leaving a fractional phase error (about 25 dB SNR on a 1 kHz tone). `audio/resample.rs` pads leading zeros so the delay is whole output frames and drops them: 65.8 dB at 48 kHz, 59 to 72 dB at 22.05, 32 and 96 kHz.

Why: Without the padding a fractional phase error stays.

## 2026-12-16 · L4 #04 · FLAC sets the minimum block size

FLAC: `flacenc` 0.5.1 passes the exact round trip (24-bit encode, symphonia decode) once STREAMINFO's minimum block size is set to the fixed block size. Unpatched, flacenc records the short last frame as the minimum and symphonia's FLAC reader cannot sync the stream (`UnexpectedEof` on probe). So `Format::Flac` stays.

Why: Without the patch symphonia cannot read the file back.

## 2026-12-16 · L4 #04 · When ffmpeg takes over decoding

ffmpeg fallback triggers only when symphonia's probe or decoder creation reports `Unsupported` (Opus, unknown containers, garbage). A decode error inside a supported format is an Input error; corrupt packets are skipped. symphonia 0.6.1 has no Opus decoder.

Why: symphonia cannot decode every format, Opus among them.

## 2026-12-16 · L4 #04 · `hound` in tests, and `rubato` re-exports

`hound` is a dev-dependency of core's tests as well as a dependency (the tests write odd-channel and odd-rate WAV inputs). `rubato` re-exports `audioadapter-buffers`, so core names no extra crate.

Why: The tests write WAV inputs, and the re-export spares core a crate.

## 2026-12-16 · L2 #05 · Registry chunk parameters are per arch

Registry `[model.chunk]` is per-arch (D7). `mel-band-roformer`: `n_fft, hop, dim_t, num_overlap` (existing entry unchanged). `mdx-net`: `n_fft, hop, dim_f, dim_t, overlap, compensate` (all required; `overlap` is the chunk overlap fraction, 0.25 for Voc_FT; `compensate` is 1.021 for Voc_FT; values from `fixtures/golden/mdx/params.json`, `model_real`). A field from another arch's set, a missing field or an unknown `arch` is a manifest error. Rust: `ChunkParams::{Roformer(RoformerChunk), Mdx(MdxChunk)}`. L5 adds the Voc_FT entry with `arch = "mdx-net"`, `n_fft = 7680`, `hop = 1024`, `dim_f = 3072`, `dim_t = 256`, `overlap = 0.25`, `compensate = 1.021`.

Why: MDX-Net needs other parameters than Roformer, so a wrong set must be an error.

## 2026-12-16 · L2 #05 · One error for running out of memory

`sstem_engine::Error::OutOfMemory { message }` (D8): any ORT failure (load or run) whose message contains "failed to allocate memory", "out of memory" or "bad_alloc", case-insensitive. Runtime re-exports the engine error as `EngineError`. Strings are unconfirmed until #07 sees a real OOM.

Why: Only the engine knows ONNX Runtime, so it classifies its messages.

## 2026-12-16 · L2 #07 · The classifier matches a real CUDA message

Real CUDA out-of-memory (4 fp32 Mel-Roformer chunks on the 16 GB card), recorded: `Non-zero status code returned while running MatMul node. Name:'/layers.0.0/layers.0.0/attend/MatMul' Status Message: ...bfc_arena.cc:360 onnxruntime::BFCArena::AllocateRawInternal Available memory of 8421960960 is smaller than requested bytes of 9309703680`. The classifier now also matches "is smaller than requested bytes"; "Failed to allocate memory", "out of memory" and "bad_alloc" stay.

Why: A real out-of-memory failure used wording that was not matched.

## 2026-12-16 · L2 #07 · CUDA arena is capped below free VRAM

The CUDA arena is capped at free VRAM minus the 1024 MiB margin (`sstem_engine::Options::gpu_mem_limit_mib`, set by runtime's `Host::load`). Uncapped, the arena took the whole card, so the oversized batch died in a kernel launch ("CUDA failure 2: out of memory" in Softmax) and the CUDA context stayed broken: the retry failed and every later CUDA load in the process failed too. Capped, the failure comes from the arena, the split to 2 then 1 chunks runs, and the output equals a plain batch-1 run bit for bit.

Why: An uncapped arena broke the CUDA context, so the retry could not work.

## 2026-12-16 · L2 #07 · cuDNN engine libraries are preloaded

Engine preloads every `cudnn_engines*` library with the other managed CUDA libraries. cuDNN loads them by bare name at the first convolution (MDX-Net's input conv), which the search path does not cover, so Voc_FT failed on CUDA with "Could not locate cudnn_engines_tensor_ir64_9.dll". Mel-Roformer has no convolution and never hit it.

Why: cuDNN loads them by bare name, which the search path does not cover.

## 2026-12-16 · L2 #07 · Voc_FT VRAM per chunk

Voc_FT VRAM per chunk (fp32, batch 1, eval clip, `nvidia-smi` peak over idle as in the spike): 2252 MiB. L5's registry entry takes `vram_per_chunk_mib = 2252`.

Why: The registry entry needs the figure to plan batches.

## 2026-12-16 · L2 #07 · Voc_FT parity uses the file-path stems

Voc_FT parity reference is `ref/mdx-cpu/file-pipeline/*.wav` (audio-separator's `separate` file path, 16-bit WAV), not `ref/mdx-cpu/{vocals,instrumental}.wav`. The latter come from `separate_numpy`, whose vocals are 0.9/0.9925 = 0.907 times the file path's (the numpy path takes the "original peak" after the mix was normalised in place); core mirrors the file path, as P14 and D6 say. Against the file-path stems core scores 70.45 / 74.89 dB on CPU, close to the 16-bit quantisation floor (77 / 82 dB). Against the numpy stems the same output scores 19.8 / 25.4 dB.

Why: Core mirrors the reference's file path, not its numpy path.

Replaced by: 2026-12-16 · L5 #05 · `fast` is `mdx-kuielab-a-vocals` (only the real-model tests, now on that model; the Python goldens stay)

## 2026-12-16 · L4 #02 · `doctor` reports no free disk space

`doctor` reports the cache root and its size but no free-disk figure (D12): std has no API for it and `sysinfo` was rejected in L3.

Why: std has no API for it and `sysinfo` was rejected.

## 2026-12-16 · L4 #06 · Release binary timing on the eval clip

Release binary, eval clip (68.03 s), RTX 5060 Ti, temp cache seeded with model, ORT and CUDA libraries: `separate --json` ran on `cuda` fp16 in 8.44 s wall (cold process, model load included); the rerun came back `cached: true` in 0.01 s. `device` and `precision` come from `Separator::placement()` and are absent on cached results.

Why: not recorded

## 2026-12-16 · L5 #05 · `fast` is `mdx-kuielab-a-vocals`

`fast` = `mdx-kuielab-a-vocals`: `n_fft = 6144`, `hop = 1024`, `dim_f = 2048`, `dim_t = 512`, `overlap = 0.25`, `compensate = 1.035` (UVR `model_data_new.json` by hash; 512 frames confirmed on the ONNX input). fp32 ships as the authors' opset-13 ONNX unmodified (P17's opset >= 17 applies to our own exports; no re-export). fp16 passes D5 (median SDR loss -0.003 dB vocals, 0.000 dB instrumental) and ships. VRAM per chunk: 1974 MiB fp32, 1324 MiB fp16. The audio-separator reference needs `segment_size = 512`: at its default 256 it converts a 512-frame graph to PyTorch. Voc_FT's real-model tests are replaced by this model's; its Python goldens stay.

Why: Voc_FT has no licence that allows shipping it, and this MDX-Net vocals model is MIT.

## 2026-12-22 · L6 · Links prefer AAC or MP3 audio

Links are fetched with `-f bestaudio[acodec^=mp4a]/bestaudio[acodec=mp3]/bestaudio`: YouTube's best audio is Opus, so plain `bestaudio` failed every YouTube link on a machine without ffmpeg. Verified on "Me at the zoo" with ffmpeg off PATH (format 140, AAC 130k).

Why: Plain best audio is Opus, which failed without ffmpeg.

## 2026-12-22 · L7 · P3 · UVR models are downloaded, licence unknown

UVR files download from TRvlvr's `all_public_uvr_models` release with size and SHA-256 pinned, never re-hosted or bundled, licence shown as `unknown`; the maintainer accepted the licence risk on 2026-12-22. This revises "Unclear licence = not shipped" for UVR download entries only. Docs credit UVR and the model authors; the UVR name and logo are not used as branding.

Why: The maintainer accepted the licence risk so that UVR's models can be offered.

## 2026-12-22 · L7 · P5 · Model id is the UVR file stem

Model id is the UVR file stem. `--model <id>` conflicts with `--preset`; `--preset` still takes a preset or id. UVR entries report `preset: ""`.

Why: UVR users know these names, and the JSON output stays compatible.

## 2026-12-22 · L7 · P9 · No `--segment-size`

No `--segment-size`: the checked MDX graphs have a fixed length (128, 256 or 512 frames), and only UVR's PyTorch conversion changes it.

Why: The checked graphs have a fixed length.

## 2026-12-22 · L7 · P11 · MP3 output at 320 kbps CBR

MP3 output is 320 kbps CBR through `mp3lame-encoder` (LGPL-3.0, builds LAME from source and links it statically), with a licence notice in `README.md`.

Why: UVR offers MP3, and this needs no ffmpeg.

## 2026-12-23 · L8 · D1 · Only bare `sstem` prompts

Only bare `sstem` prompts, and only with stdin, stdout and stderr all terminals and no `--json`; otherwise it exits 2 naming `separate <INPUTS>`. `separate` without inputs never prompts, so scripts and agents cannot hang on a question.

Why: Scripts and agents must not hang on a question.

## 2026-12-23 · L8 · D2 · Saved settings are one `settings.json`

Saved settings are one `settings.json` in `SSTEM_CONFIG`, else the platform config directory, resolved like the cache root (no `dirs` crate), JSON via `serde_json`, written to a temp file and renamed. `cache clear` never touches it.

Why: It follows the cache root's rules, needs no new dependency and can be tested.

## 2026-12-23 · L8 · D4 · Flags beat saved settings

Precedence: explicit flag, then `--settings`, then the default. An explicit `--model` or `--preset` drops the saved stems, overlap and denoise, which belong to the saved model. A saved denoise cannot be switched off by a flag (no `--no-denoise`).

Why: Saved stems, overlap and denoise belong to the saved model.

## 2026-12-23 · L8 · Prompts use unlocked streams

`main.rs` passes unlocked stdin, stdout and stderr: the prompts use the same streams and the stdin lock is not reentrant.

Why: The stdin lock is not reentrant.

## 2026-12-23 · L9 · P12 · Python only converts VR models

Python runs once per VR model, to convert its `.pth` to ONNX on the user's machine with a pinned uv and the converter's lock file; the DSP is Rust, ported from riff-sing with audio-separator's MIT notice. The `.pth` SHA-256 is checked before `torch.load(weights_only=True)`. This revises program 1 P4 ("no Python at runtime"). Nothing is re-hosted.

Why: Nothing has to be re-hosted, and working DSP is reused.

## 2026-12-23 · L9 · D2 · VR registry entries

VR registry entries are `arch = "vr"` with `layout`, `arch_size` and `nout` / `nout_lstm` when UVR lists them, derived by `build.py`; the layouts go into a generated `vr-layouts.toml`. The binary never guesses from file size.

Why: A generated snapshot keeps the binary from guessing and the DSP crate free of serde.

## 2026-12-23 · L9 · D3 · Which VR models use v5.1

A model uses the v5.1 network and DSP when `arch_size` is 56817 or 218409, or `nout` is set, as audio-separator decides.

Why: Parity with audio-separator.

## 2026-12-23 · L9 · D4 · One ONNX per VR model

One ONNX per model with dynamic batch and window axes serves windows 320, 512 and 1024. ONNX against PyTorch is at least 84 dB. The converter pins torch 2.16.0 and onnx 1.20.0 and uses the TorchScript exporter.

Why: One file then serves all three window sizes.

## 2026-12-23 · L9 · D5 · uv is pinned and stays in the cache

uv 0.14.0 is pinned by SHA-256 like deno; `convert.py` is a PEP 723 script with a committed lock file, CPU torch and uv-managed Python, all under the cache's `tools/`. Without `managed-tools`, uv comes from PATH. Measured on Windows: about 210 MB to download, 850 MB on disk; the first pull of `UVR-DeNoise-Lite` into an empty cache took 40 to 60 s.

Why: It works like yt-dlp and deno, and clearing the cache removes it all.

## 2026-12-23 · L9 · D6 · VR models are converted on first use

Pull or first use downloads, verifies, converts and deletes the `.pth`. A model counts as downloaded when its ONNX matches its stamp (source SHA-256, converter revision, ONNX size). A conversion failure reports kind `download` (exit 3).

Why: Only one copy stays on disk.

## 2026-12-23 · L9 · D7 · VR parity reference uses polyphase

The parity reference forces polyphase for all band resampling, as audio-separator does on Apple silicon; Rust has only that resampler. The return to 44.1 kHz of 32000 and 33075 Hz models uses the existing rubato path, which is closer to the reference's soxr_hq.

Why: Matching the Windows default would need a second resampler.

## 2026-12-23 · L9 · D8 · VR flags and their ranges

`--window` is 320, 512 or 1024, `--aggression` -100 to 100, `--post-process` uses the fixed threshold 0.2. On a model of another method each is an input error.

Why: The ranges and defaults are audio-separator's.

## 2026-12-23 · L9 · D9 · VR files are fp32 only

VR files are fp32 only. VRAM per chunk is measured at window 320 (1061 to 9155 MiB) and scaled by window / 320 for batch planning, which overestimates at 1024. Verification: 26 of 26 `runtime-tested`, lowest stem 46.77 dB (`woodwinds` of `17_HP-Wind_Inst-UVR`). CUDA speed on the 68 s clip, load included: 2.6x (`8_HP2-UVR`) to 36.3x (`UVR-DeNoise-Lite`) real time.

Why: Overestimating VRAM is safe, and the out-of-memory retry covers errors.

## 2026-12-23 · L9 #06 · `MGM_HIGHEND_v4` is unsupported

`MGM_HIGHEND_v4` is listed as unsupported: its pre-1.6 checkpoint is refused by torch 2.16.0 with `weights_only=True`. We did not weaken that check or pin an older torch. 26 of UVR's 27 VR v5 and v4 models run.

Why: Loading it would need a weaker check or an older torch.

## 2026-12-25 · L13 · P4, D2 · Stem is a Tauri app in `app/`

The desktop app "Stem" is Tauri, React and Vite in `app/`, Windows only, and calls the crates directly. `app/src-tauri` is its own Cargo workspace: the root one is checked on Linux and macOS and built by `dist`, and Tauri there would need WebKit packages.

Why: Tauri in the root workspace would need WebKit packages on Linux.

## 2026-12-25 · L13 · D3 · App checks have their own script

App checks are `scripts/check-app.sh`; `scripts/check.sh` calls it on Windows when `CI` is unset. CI does not check the app yet.

Why: The app's CI was left for the next loop.

Replaced by: 2026-12-25 · L14 · D1 · CI checks the app (only that CI does not check the app, and the `CI` guard)

## 2026-12-25 · L13 · D4 · Shared batch logic is `sstem-batch`

What the CLI and the app share (batch run, sidecar, saved settings) is `crates/sstem-batch`, without clap or Tauri. Globs, stdin and Ctrl+C stay in the CLI.

Why: The app must not pull in the CLI.

## 2026-12-25 · L13 · P6, D14 · The app splits to FLAC

Splitting in the app always writes FLAC, which measured 10 times faster to write; export converts. Separate stems export at their own level; the mix uses the lanes' volume, mute and solo, so what is heard is what is saved. An export never replaces the FLACs of another split.

Why: FLAC is much faster to write, and the export is what is heard.

## 2026-12-25 · L13 · P7 · The app keeps original levels

"Keep original levels" is on by default in the app. The CLI still normalises unless `--no-normalize`.

Why: The stems then keep the levels of the song.

## 2026-12-25 · L13 · D7 · Where the app writes stems

Stems go to `<Save to>/<song>/<song>.<stem>.flac` (default `Music\Stems`), a sample to `<song>.sample`, and another input of the same name to `<song> (2)`. Splitting the same song again replaces its stems.

Why: No song may silently overwrite another.

## 2026-12-25 · L13 · D8, D9 · A run keeps its settings

A run keeps the settings it started with; songs added during it join it, a song marked Ready again waits for the next. Another model resets the kept stems and the method settings, as the CLI does.

Why: not recorded

## 2026-12-25 · L13 · D10, D11 · The app has its own `app.json`

The app keeps its choices in `app.json` and never writes the CLI's `settings.json`, which the CLI rewrites whole. The queue is not kept across restarts.

Why: The CLI rewrites its file whole and would drop the app's fields.

## 2026-12-25 · L13 · D13 · The player is Web Audio

The player is Web Audio in the webview; Rust returns a known song's FLAC bytes through a command. No asset protocol and no Rust audio crate.

Why: It plays the lanes in step with mute, solo and volume, with no new dependency.

## 2026-12-25 · L13 · P17 · Screens use only design parts

Screens are composed from the parts in `app/src/design/`; `check:design` and the gallery test keep it so. Rules: `docs/design.md`.

Why: A design system was wanted before any screen, not parts pulled out afterwards.

Replaced by: 2026-12-25 · Stem is built from the design library (only that all parts are Stem's own)

## 2026-12-25 · L13 #12 · A panic is caught per song

A library panic is caught per song and per model download. The batch is dropped after one, because the model may be half changed; the next song loads it again.

Why: The model may be left half changed.

## 2026-12-25 · L13 #12 · The window holds running exports

The window, not the player, holds running exports. One that ends after Back or "Split again" is told on the main screen, a failure before a success.

Why: An export can end after its screen is left, and its result must still be told.

## 2026-12-25 · L13 #12 · Closing waits for the export being written

D19 extended: closing hides the window at once, waits up to 5 s for the worker and then up to 60 s for the file an export is writing; no further file is started. Killing the write would leave a `.part` file, or an ffmpeg that still holds it.

Why: Killing the write would leave a partial file.

## 2026-12-25 · L14 · D1 · CI checks the app

CI checks the app: the Windows job of `ci` has Node and pnpm, and `scripts/check.sh` runs `scripts/check-app.sh` on every Windows machine. This revises L13 D3.

Why: The same checks then run locally and in CI.

Replaced by: 2026-12-25 · sstem is on the shared project template (only the job: the Windows checks run in `platforms.yml`)

## 2026-12-25 · L14 · D3, D4 · The app's cache folder is set at start

The app settles its cache folder once, at start: `SSTEM_CACHE`, else the folder chosen in Settings (`cacheFolder` in `app.json`), else the platform's. ONNX Runtime loads from one path per process, so "Change" counts from the next start; nothing is moved or deleted. The cache is `<picked folder>\sstem`, or the picked folder when it has that name. A folder `sstem` that holds anything but a cache is refused, because a later clear would delete its `tools` or `models`.

Why: ONNX Runtime loads from one path per process, and a later clear must not delete other files.

## 2026-12-25 · L14 · D5, D6 · The app's "Clear cache" is narrow

The app's "Clear cache" deletes only `models`, `ort`, `cuda` and `tools`, each as a whole or not at all, and the notice names what stayed. Windows renames a folder with a loaded library in it but does not delete the file, so loaded libraries are looked for before the rename. `sstem cache clear` still empties the root.

Why: Anything else in the folder is not the app's, and a partly deleted library set breaks the next split.

## 2026-12-25 · L14 · D7 · "Memory limit" counts from the whole card

"Memory limit" counts from the whole card, others' use included, as the blocks on the screen show it. Each load gets the limit less what is in use at that moment as `max_memory_mib`. All the way right is no limit.

Why: Only then are the blocks on the screen true.

## 2026-12-25 · L14 · D9 · A missing precision counts as "Auto"

A precision chosen in the app that a model has no file for counts as "Auto" for that model: VR models are fp32 only. The CLI still refuses it.

Why: VR models have no fp16 file and must not fail for it.

## 2026-12-25 · L14 · P12, D13 · The installer is unsigned NSIS from `dist`

The app's installer is NSIS, unsigned and per user, built by `build-app.yml` as one more `local-artifacts-jobs` entry of `dist`, so pull requests prove it and the release attaches it. `release.yml` stays generated.

Why: There is no certificate, and pull requests and releases build it the same way.

Replaced by: 2026-12-25 · sstem is on the shared project template (only that pull requests prove the installer)

## 2026-12-25 · L14 · D15 · Screenshots come from Edge with Node

`pnpm --dir app screenshots` drives the installed Edge over the DevTools protocol with Node only, on the preview boards. It draws in software, so two runs give the same files and the graphics card is not used.

Why: This gives the exact size and the same files each run, with no new dependency.

## 2026-12-25 · sstem is on the shared project template

`sstem` takes `project-template` v1.2.0: CI, format and lint settings, licence texts and the shared block of `AGENTS.md` come from it. A push to `dev` and a pull request run the checks on Linux and Windows; macOS runs at a `v*` tag or by hand. `ci.yml` is the template's, so the Windows run is in this repo's `platforms.yml`. A pull request builds no installers; the proof before a tag does ([release.md](release.md)). Releases still start from a tag. The app uses the standard names for parts, props and tokens, with the same look.

Why: Shared files change in one place, and a push or pull request no longer waits for macOS runners or builds installers.

Rejected: changing the template for one repo; Windows checks only at a tag; releases started by hand.

Replaced by: 2026-12-25 · Stem is built from the design library (only the standard names and "the same look")

## 2026-12-25 · Stem is built from the design library
The window's frame, the shared parts, the tokens and the design check come from `@ngtongsheng/design-system` v0.2.0, and
the look follows it. Stem keeps its colour map and the parts that only it has, in `app/src/design/`. A library part is used
as it is; a fault in it is fixed in the library. "Choose a model" is the library's wide dialog, so its list scrolls.

Why: One set of parts gives my apps one look, and a fix in a part reaches all of them.

Rejected: own copies of the shared parts; a wider dialog of Stem's own.

## 2026-12-26 · Stem is on design library v0.4.0

Stem takes `@ngtongsheng/design-system` v0.4.0 and uses its `Heading`, `Paragraph`, `Figure`, `DropZone`,
`LabelledSlider`, `Popup` and `ScrollArea` in place of its own copies. The export popup is the library's wide one by the
Export button. Two small own parts stay: `SliderRow` (Memory limit on one row) and `CardScroll` (the library's
`ScrollArea` reaching into a card's padding).

Why: A part that other apps need too is fixed once, in the library. `SliderRow` stays because the library's
`LabelledSlider` puts the value above the bar and only Stem needs one row. `CardScroll` stays because the library puts
padding on the content, and both scrolling cards need the same reach so that focus rings and tooltips are not cut.

Rejected: keeping the own copies; Memory limit with its value above the bar; the reach written twice in screens.

## 2026-12-26 · Stem's app icon follows the shared logo system
The icon is the "Fork" drawing of the logo system that my apps share. `app/src-tauri/icons/icon.svg` is the source; the
other files there come from it with `tauri icon`.

Why: One logo system gives my apps one look, and one source file keeps every size the same drawing.

## 2026-12-26 · Stem is on design library v0.6.0
Stem takes `@ngtongsheng/design-system` v0.6.0, shows its app icon in the bar, and uses the library's `EmptyArea`,
`SettingRow`, `PathField` and round button in place of its own parts and `play-button.css`. Two own parts that look
close to library ones stay: `DownloadBar` and `CardScroll`.

Why: A part that other apps need too is fixed once, in the library. `DownloadBar` stays because a download moves and
keeps Stem's yellow, while the library's yellow tone `waiting` stands still. `CardScroll` stays because the library's
`ScrollArea` does not reach into a card's padding, which the bar beside the content and the tooltips need.

Rejected: wrappers that keep the old props; `tone="waiting"` for a running download.
