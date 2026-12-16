# Loop 01: Spike and workspace
Program: 01-v0-1
Orchestrator: frontier
## Goal
Prove on the Windows RTX 5060 Ti that Mel-Band Roformer vocals runs on `ort` with a Rust STFT and chunk
overlap-add: fp32 output SNR >= 40 dB vs PyTorch, CUDA wall time <= 1.5x PyTorch CUDA (gate P8), and measure
fp16 SDR loss (P7). Leaves a working Cargo workspace, CI, `scripts/check.sh`, `scripts/gpu.sh`, the PyTorch
reference + export tooling, `riff-stem-dsp`, `riff-stem-engine`, and `docs/spike.md` with the gate verdict.

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P3 | `ort` `=2.0.0-rc.15`; STFT/iSTFT and overlap-add in Rust outside the graph; only `riff-stem-engine` names `ort` | see program | candle, tract |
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
| D1 | Reference stack: `uv` project in `tools/reference`, `[tool.uv] environments` limited to Windows x64 and Linux x64 (audio-separator 0.49.1 needs torch >= 2.13 on macOS; the Mac row moves to L6). Pins: Python 3.12, `audio-separator[gpu]==0.49.1`, torch/torchaudio from the cu128 index at the lowest version that satisfies audio-separator on win/linux and supports sm_120 (record it), `musdb`, `onnx`, `onnxconverter-common`, `onnxruntime` (CPU only: ORT parity runs on the CPU EP here; CUDA EP parity is proven in Rust, tasks 05-06, so torch's CUDA 12 libs never mix with CUDA 13), `numpy`. Lockfile committed. ffmpeg/ffprobe on PATH is required by `musdb`/stempeg (owner action) | reproducible reference on the RTX card; no CUDA 12/13 mix in one venv | conda, system Python, onnxruntime-gpu in the torch venv |
| D2 | Model = the Mel-Band Roformer vocals checkpoint by KimberleyJSN as audio-separator lists it (the same one huggingface.co/audiojs/mel-roformer exported). Task 02 records the exact filename, yaml and licence evidence in `docs/spike.md` | owner's default preset P5 | BS-Roformer (L5) |
| D3 | Eval clip = the first 10 MUSDB18 test-subset previews (7 s each, from `musdb.DB(download=True, subsets="test")`), concatenated to one 44.1 kHz stereo WAV (~70 s) with matching concatenated vocals/accompaniment ground truth and a JSON of track offsets. All in `scratch/eval/` | one realistic clip that exercises chunk overlap; per-track SDR by offsets | real songs (licence) |
| D4 | Metrics: SNR(ref, out) = 10*log10(sum(ref^2)/sum((ref-out)^2)) over both channels per stem; SDR = the same formula against MUSDB ground truth, the median over the 10 tracks, skipping tracks whose reference stem has zero energy (count logged). Timing boundary = the demix call only (chunk loop incl. STFT/iSTFT, after audio is in memory, before writing), `torch.cuda.synchronize()` before stopping the clock; Rust timed at the same boundary; full-pipeline times recorded too. Median of 3 warm runs; cold time (incl. load) recorded. Pinned and recorded on both sides: same batch size and overlap, `use_autocast=False`, TF32 explicitly off on torch (`torch.backends.cuda.matmul.allow_tf32=False`, cudnn too) and ORT CUDA EP `use_tf32=0` for the fp32 gate (a TF32-on row may be added for information) | simple, reproducible, matches the leaderboard style ("SDR" as in museval's global variant) | museval BSS-eval v4 (slow) |
| D5 | The ONNX graph takes and returns spectrogram tensors with fixed shapes for one chunk (batch dim dynamic); IO stays fp32 in both the fp32 and fp16 exports (the fp16 model casts inside) | fixed shapes suit CoreML/TensorRT; one Rust code path for both precisions | fp16 IO |
| D6 | Chunking/overlap-add follows audio-separator 0.49.1's Roformer path (`mdxc_separator.py` demix in the venv) exactly: chunk size and `num_overlap` from the model yaml, its fade/window and its normalisation. Ported from the installed source, not from memory | the 40 dB bar needs the same maths | own scheme |
| D7 | Spike CUDA libraries: ort's prebuilt CUDA build needs CUDA >= 13.2 and cuDNN >= 9.23 (ort EP docs). Install NVIDIA's PyPI wheels pinned to exact versions (`nvidia-cuda-runtime` >= 13.2, the matching cuBLAS 13.x, `nvidia-cudnn-cu13` >= 9.23) into a separate `uv` venv `scratch/cuda-libs`. `scripts/gpu.sh` adds every `bin`/`lib` folder under `scratch/cuda-libs` to PATH (Windows) or LD_LIBRARY_PATH (Linux) when it exists, so commands never need a `PATH=` prefix. Every CUDA run asserts the active provider is CUDA (no silent CPU fallback). Exact wheel names, versions, sizes recorded in `docs/spike.md` for L3 (P10) | no toolkit install; the same source L3 can manage | CUDA toolkit installer |
| D8 | Goldens: committed goldens in `fixtures/golden/dsp/` (< 300 KB total) use scaled-down parameters through the same code path (n_fft 256, hop 64, chunk 8192 samples, the model's overlap count and fade logic, 0.5 s signals); goldens at the model's real parameters live in `scratch/golden/` and their tests skip when absent. Chunk-scheme goldens use a deterministic non-trivial "network": per-bin, per-frame-within-chunk gain `g(f,t) = 0.5 + 0.4*sin(0.37*f + 0.11*t)`, so offset and fade bugs show. Bars for identical-maths DSP: >= 90 dB SNR. A tiny ONNX test model (< 50 KB, IO contract D5) is committed in `fixtures/onnx/`; everything model-sized stays in `scratch/` | CI without weights; identity masks hide bugs | full-size goldens (MBs), identity network |
| D9 | Spectrogram layout (complex as real/imag axis order, stereo/frequency interleave) is read from the model code in task 02 and written into `fixtures/golden/dsp/params.json`; task 03 exports to that layout and task 04 implements it, so 03 and 04 can run in parallel | removes a race between 03 and 04 | 04 depends on 03 |
| D10 | Every task starts with `bash scripts/gpu.sh --restore` (idempotent: restarts the AI stack if a previous run was killed). Long GPU jobs (> 5 min) run as background commands with their output in `scratch/logs/` | a tool-call timeout kills the shell without running traps | |

## Tasks
| # | Task | Status | Depends | Tier |
|---|---|---|---|---|
| 01 | Workspace, CI, check.sh, gpu.sh | done | | standard |
| 02 | PyTorch reference, eval clip, goldens | done | 01 | standard |
| 03 | Mel-Roformer ONNX export + verify | done | 02 | frontier |
| 04 | riff-stem-dsp: STFT, iSTFT, Roformer chunking | done | 02 | frontier |
| 05 | riff-stem-engine: ort sessions + providers | done | 03 | standard |
| 06 | Spike benchmark + gate report | done | 04, 05 | frontier |

## Owner actions
- Before #01: Windows driver, toolchain, ffmpeg, gh sign-in, clone (program Owner actions, steps 0-6). Task #01 creates `gpu.sh`, so it skips the `--restore` start step.
- After #06 (optional, not gating): boot omarchy and run `bash scripts/spike-run.sh linux`; it appends a row to
  `docs/spike.md`. The Mac CoreML row is measured in L6 (D1).

## Log
<!-- one line per event: YYYY-MM-DD · #NN · result · next -->
2026-12-13 · loop · planned · #01
2026-12-16 · #01 · started · claude-subagent standard · usage stale
2026-12-16 · #01 · decision · gpu.sh detects stack by process: basalt.exe = default (no bootstrap arg), llama-server.exe = bonsai; bootstrap.bat takes no qwen4 arg · matches bootstrap.bat's real interface
2026-12-16 · #01 · decision · gpu.sh lock = scratch/gpu.lock/holders/<pid> with dead-holder pruning, guarded by scratch/gpu.mutex · detects killed runs and supports parallel callers
2026-12-16 · #01 · decision · gpu.sh polls health-check.bat up to 60 s after restart, warns without changing exit status · restore must never mask the command's result
2026-12-16 · #01 · decision · CI-green acceptance checked after the loop pushes dev (merge step) · CI only runs on dev
2026-12-16 · #01 · done · check.sh, gpu.sh normal/false/nested/kill tests verified by orchestrator · #02
2026-12-16 · #01 · usage stale · 8 min · tier standard · runner claude-subagent
2026-12-16 · #02 · started · claude-subagent standard · usage stale
2026-12-16 · #02 · decision · audio-separator installed without [gpu] extra; onnx-weekly excluded by uv override; audioread + soundfile explicit; torch 2.7.0+cu128 (first with sm_120) · keeps CUDA 12 ORT out of the torch venv (D1)
2026-12-16 · #02 · decision · committed goldens use a 10,600-sample signal (not 0.5 s) as raw LE f32 with shapes in params.json; 0.5 s set lives in scratch/golden · 0.5 s stereo alone breaks the 300 KB cap; 10,600 is the shortest length where overlap 1 and 4 schedules differ
2026-12-16 · #02 · decision · chunk tensors in scratch/ref/chunks/chunk{idx}_{in,out_<device>}.npy · one folder, device in name
2026-12-16 · #02 · finding · model num_overlap=1 (tail chunk shifted to len-chunk), batch ignored by audio-separator, mix and stem peak-normalised to 0.9 only above 0.9, instrumental = mix - vocals; layout [batch, freq*2+channel, time, 2] · tasks 03/04/06 must match
2026-12-16 · #02 · finding · baseline PyTorch CUDA warm demix 7.89 s on 68.03 s clip; P8 bar <= 11.83 s. Licence MIT by HF card tag only, no LICENSE file · owner call before L2 publishes weights
2026-12-16 · #02 · done · orchestrator reran eval_clip, goldens (284K), record cuda + cpu (vocals SNR 47.9 dB), check.sh · #03
2026-12-16 · #02 · usage stale · 35 min · tier standard · runner claude-subagent
2026-12-16 · #03 · started · claude-subagent frontier · usage stale
2026-12-16 · #03 · decision · graph IO mix_spec/stem_spec float32 [batch, 2050, 1101, 2]; output is the masked spectrogram (band gather, scatter-add as Gather+ReduceSum, complex multiply in graph) · Rust does only STFT, model, iSTFT; no ScatterElements keeps every EP usable
2026-12-16 · #03 · decision · export.py retargets 240 no-op Cast(to=FLOAT) to FLOAT16 after onnxconverter-common 1.16 conversion and rewrites stem_spec static dims · converter and tracer bugs; checker passes
2026-12-16 · #03 · decision · .gitignore un-ignores fixtures/onnx/*.onnx · tiny CI model must be committed
2026-12-16 · #03 · finding · fp32 CPU EP 122-126 dB SNR vs PyTorch; fp16 41.6-44.6 dB on CPU EP (CUDA EP fp16 may be lower) · #06 decides fp16 by SDR (P7). tools/reference/README.md lacks export/verify rows (follow-up)
2026-12-16 · #03 · done · orchestrator reran verify_onnx.py (fp32 within bar), tiny.onnx 2,056 B, check.sh · #04
2026-12-16 · #03 · usage stale · 20 min · tier frontier · runner claude-subagent
2026-12-16 · #04 · started · claude-subagent frontier · usage stale
2026-12-16 · #04 · decision · golden test hardcodes goldens.py SETS parameters and checks file sizes instead of parsing params.json · avoids a serde_json dev-dependency
2026-12-16 · #04 · decision · Chunker::run takes a spectrogram closure (STFT, closure, iSTFT per chunk); iSTFT zeroes DC/Nyquist imaginary parts like irfft · engine plugs in as the closure; realfft errors otherwise
2026-12-16 · #04 · finding · input shorter than one chunk yields one short chunk the fixed-shape model (D5) cannot take; peak normalisation and instrumental = mix - vocals are not in dsp · #06 (and later core) must pad short input and normalise
2026-12-16 · #04 · done · orchestrator reran cargo test -p riff-stem-dsp (all goldens >= 134 dB) and check.sh · #05
2026-12-16 · #04 · usage stale · 6 min · tier frontier · runner claude-subagent
2026-12-16 · #05 · started · claude-subagent standard · usage stale
2026-12-16 · #05 · decision · scripts/gpu.sh also adds x86_64 folders under scratch/cuda-libs to PATH · CUDA 13 wheels put DLLs in bin/x86_64
2026-12-16 · #05 · decision · CUDA libs pinned: cuda-runtime 13.5.76, cublas 13.11.0.59, cufft 12.5.0.65 (ort loads cufft64_12.dll), cudnn-cu13 9.29.0.40 (docs/spike.md) · D7
2026-12-16 · #05 · decision · ort rc.15 Windows prebuilt combines cuda13+directml in one set; features: Windows cuda+directml, Linux cuda, macOS coreml · no separate DirectML build needed
2026-12-16 · #05 · decision · one shared ORT environment behind a mutex; GPU tests copy provider DLLs next to the test exe; active_device() is registration-level · logged in docs/debt.md
2026-12-16 · #05 · decision · CPU acceptance on Linux/macOS CI verified after the loop pushes dev, like #01 · CI only runs on dev
2026-12-16 · #05 · done · orchestrator reran check.sh and ignored GPU tests: fp32 CUDA 124.8 dB, fp16 CUDA 44.3 dB, DirectML tiny ok, Cuda asserted · #06
2026-12-16 · #05 · usage stale · 12 min · tier standard · runner claude-subagent
2026-12-16 · #06 · started · claude-subagent frontier · usage stale
2026-12-16 · #06 · decision · CUDA EP arena_extend_strategy = SameAsRequested, hard-coded in riff-stem-engine · default power-of-two growth hit 14.7 GB on the 16 GB card, driver paged, 16.42 s (2.08x, gate fail); fixed run 6.54 s
2026-12-16 · #06 · decision · fp16 becomes the GPU default (P7): SDR delta -0.008 dB vocals, +0.003 dB instrumental vs fp32; 3.25 s warm, 6.4 GB VRAM. Parity tests and goldens stay fp32 · loss < 0.1 dB
2026-12-16 · #06 · decision · spike binary adds serde_json (spike only), hand-parsed args; input shorter than one chunk is zero-padded and trimmed · smallest path; eval clip never hits padding
2026-12-16 · #06 · finding · gate P8 PASS: CUDA fp32 SNR 47.88/52.48 dB (bar 40), warm demix 6.54 s vs PyTorch 7.89 s = 0.83x (bar 1.5x). 47.88 dB equals PyTorch CPU-vs-CUDA gap; Rust CUDA matches PyTorch CPU at ~125 dB. fp32 needs 12.5 GB VRAM (unfused attention, backlog item 7)
2026-12-16 · #06 · finding · local AI stack was already down during #06's matrix and the orchestrator rerun; gpu.sh recorded "none" and correctly did not restart it, but still printed "stopping". Restored via gpu.sh; gpu.sh now says "not running" instead · cause of the first outage unknown (likely a diagnostic run in #06)
2026-12-16 · #06 · done · orchestrator reran release build, spike-run.sh windows (4 rows, gate pass) and check.sh · merge
2026-12-16 · #06 · usage stale · 60 min · tier frontier · runner claude-subagent
2026-12-16 · vault · ~/vault/sessions/riff-stem/2026-12-16-loop-01-spike.md
2026-12-16 · loop · merged to dev
