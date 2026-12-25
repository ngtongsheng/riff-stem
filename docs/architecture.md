# Architecture

How sstem is put together. The reasons behind individual choices are in [`decisions.md`](decisions.md); the model
licences and quality numbers are in [`models.md`](models.md).

## Overview

sstem splits songs into stems, such as vocals and instrumental, on the user's own computer. The `sstem` command and the
[desktop app](#desktop-app) "Stem" are two clients of the same Rust crates. Calls go one way, downwards. Libraries return
typed errors (`thiserror`); the CLI uses `anyhow` for unexpected ones. Python runs on a user's machine only to
[convert a VR checkpoint](#vr-converter), once per model; separation is Rust and ONNX Runtime.

### One `separate` run

1. [`lib.rs`](../crates/sstem/src/lib.rs) parses the arguments ([`cli.rs`](../crates/sstem/src/cli.rs)) and picks
   JSON or human output ([`output.rs`](../crates/sstem/src/output.rs)). Bare `sstem` gets its arguments from the
   [guided run](#guided-run). [`run_options.rs`](../crates/sstem/src/run_options.rs) merges flags, saved settings and
   defaults.
2. [`inputs.rs`](../crates/sstem/src/inputs.rs) expands globs, recognises URLs and `-`, and drops duplicates.
3. For each input, [`separate_cmd.rs`](../crates/sstem/src/separate_cmd.rs) chooses the output name and calls
   [`batch.rs`](../crates/sstem-batch/src/batch.rs), which:
   - reads a URL through [`source.rs`](../crates/sstem-runtime/src/source.rs) (yt-dlp streams the audio, AAC or MP3 when offered);
   - hashes the audio and compares it with the [sidecar](../crates/sstem-batch/src/sidecar.rs). A match returns
     `cached` without loading a model;
   - decodes to 44.1 kHz stereo ([`audio/`](../crates/sstem-core/src/audio/mod.rs): symphonia, rubato, and an
     ffmpeg for what symphonia cannot read: the one on PATH, else a pinned build). Decoding comes first so a bad input never costs a
     model download.
4. The first input that needs the model loads it through
   [`separator.rs`](../crates/sstem-core/src/separator.rs) and
   [`load.rs`](../crates/sstem-runtime/src/load.rs). Later inputs reuse it; a failed load fails them the same way.
5. [`scheme.rs`](../crates/sstem-core/src/scheme.rs) applies the architecture's maths and
   [`pipeline.rs`](../crates/sstem-core/src/pipeline.rs) runs the chunks in three stages: STFT of the next batch and
   iSTFT of the previous one on their own threads while the model runs the current one. An out-of-memory batch is split
   in half and retried.
6. The model predicts one stem; the other is the mix minus that stem. Each file is written to `.part` in the `--format` (WAV, FLAC, MP3 or M4A, the last encoded by ffmpeg) and renamed. The
   old sidecar is removed before the stems are written and the new one is written after them, so an interrupted run
   never looks finished.
7. The CLI prints one report with a result per input; [`exit.rs`](../crates/sstem/src/exit.rs) maps it to the
   exit code.

Step 5 and 6 above describe the Roformer and MDX-Net chunk loop. VR models take another path.

### VR flow

[`vr.rs`](../crates/sstem-core/src/vr.rs) mirrors audio-separator's `VRSeparator`, with the band maths in
[`sstem-dsp/src/vr`](../crates/sstem-dsp/src/vr/mod.rs):

1. Split the 44.1 kHz input into the model's frequency bands (`vr-layouts.toml`) and join them into one spectrogram of the
   whole song.
2. The network predicts a mask over windows of `--window` frames; `--tta` adds a second pass with shifted windows and
   averages. Batches follow free GPU memory: the VRAM measured at window 320, scaled by window / 320. An out-of-memory
   batch is split in half and retried.
3. `--aggression` sharpens the mask and `--post-process` merges leftover artefacts (threshold 0.2).
4. The model's stem is the masked spectrogram and the other stem is the rest. Each is inverted band by band, returned to
   44.1 kHz with rubato when the model runs at 32000 or 33075 Hz, and peak-normalised unless `--no-normalize`.

### VR converter

[`convert.rs`](../crates/sstem-runtime/src/convert.rs) turns a `.pth` into ONNX when the model is pulled or first
loaded. The files in [`converter/`](../crates/sstem-runtime/converter/) (`convert.py`, its `uv` lock file with
hashes, UVR's network modules and their notices) are embedded in the binary and written into the cache.

1. The `.pth` is downloaded and its SHA-256 checked first: a checkpoint is a pickle, and it is loaded with
   `weights_only=True`.
2. [`uv.rs`](../crates/sstem-runtime/src/uv.rs) gets the pinned uv 0.14.0 (SHA-256 checked; `uv` from PATH without
   the `managed-tools` feature) and runs `uv run --locked --python 3.12`. Python, packages and uv's caches stay under
   the cache's `tools/`, and the user's `PYTHON*`, `UV_*` and virtualenv variables are removed.
3. `convert.py` exports the network's mask prediction with dynamic batch and window axes, so one file serves all windows.
4. A stamp beside the ONNX file records the checkpoint's SHA-256, the converter revision (a hash of the embedded files)
   and the ONNX size. A model counts as downloaded only when they match. The `.pth` is then deleted.

A `convert` event (`what`, `done`) goes out at the start and the end. A failed conversion reports kind `download` (exit
3), keeps the `.pth` for a retry and leaves no ONNX file.

### Guided run

[`guided_cmd.rs`](../crates/sstem/src/guided_cmd.rs) prompts only when stdin, stdout and stderr are terminals and
`--json` is absent. [`wizard/`](../crates/sstem/src/wizard/mod.rs) turns the answers into `separate` arguments, which
go through the same parser and run as typed ones:

- [`state.rs`](../crates/sstem/src/wizard/state.rs): which question comes next and which flags the answers stand for.
  Pure, so tests answer it without a terminal.
- [`question.rs`](../crates/sstem/src/wizard/question.rs): a question and the check its reply must pass.
- [`prompts.rs`](../crates/sstem/src/wizard/prompts.rs): the only file that draws prompts (`cliclack`).
- [`command.rs`](../crates/sstem/src/wizard/command.rs): the equivalent command, quoted for the shell.

A new method adds its questions in `method_settings` and their flags in `Wizard::flags`.

### Human output

On a terminal, events draw progress bars ([`progress_bars.rs`](../crates/sstem/src/progress_bars.rs)), and
`models list` and `doctor` print tables ([`table.rs`](../crates/sstem/src/table.rs)) fitted to its width. Neither
appears in JSON output.

### JSON contract

Stdout carries exactly one JSON object per run, stderr NDJSON events. Every shape is a type in
[`contract.rs`](../crates/sstem/src/contract.rs); nothing else builds JSON. `sstem describe` generates the JSON
Schema from those types, and a test compares it with the committed
[fixture](../crates/sstem/tests/fixtures/contract.schema.json). The contract has its own semver
(`SCHEMA_VERSION`), bumped with every fixture change.

### ONNX Runtime is process-wide

No ONNX Runtime is linked into the binary. The runtime downloads it and
[`library.rs`](../crates/sstem-engine/src/library.rs) loads it by full path (`ort`'s `load-dynamic`). ONNX Runtime
allows one library and one environment per process, so every engine shares them, and loading a second library is an
error.

Two sets exist ([`ort_lib.rs`](../crates/sstem-runtime/src/ort_lib.rs)):

- `base`: CPU, plus CoreML on macOS.
- `cuda`: CUDA and CPU, so a fallback from CUDA to the CPU stays in the same process. Its NVIDIA libraries
  ([`cuda.rs`](../crates/sstem-runtime/src/cuda.rs)) are loaded before the first session; nothing is added to
  `PATH`.

An app that embeds `sstem-core` gets the same rule: it cannot also load a different ONNX Runtime.

### Device chain and locks

[`plan.rs`](../crates/sstem-runtime/src/plan.rs) holds the `auto` order: CUDA then CPU on Windows and Linux, CoreML
then CPU on macOS. CUDA is tried only when [`gpu.rs`](../crates/sstem-runtime/src/gpu.rs) reads a new enough driver
from `nvidia-smi`, so a machine without one never downloads the CUDA set. A device that fails emits a `fallback` event
and the next one is tried. A forced `--device` fails instead. Model download, disk and lock errors stop the run: they
are not device failures. GPUs default to fp16, the CPU to fp32.

[`lock.rs`](../crates/sstem-runtime/src/lock.rs) holds one file lock per device, the CPU included, for as long as the
model is loaded. Waiters queue by ticket in arrival order and receive `queued` events. The operating system releases
the lock of a dead process. The lock covers sessions, not downloads.

On CUDA the batch size comes from free GPU memory and the model's `vram_per_chunk_mib`, keeping 1024 MiB spare, and the
ONNX Runtime arena is capped at the same limit so that running out of memory fails cleanly. Other devices use batch 1.

## Parts

### Crates

Six crates, and the [desktop app](#desktop-app) on top of them. Each is in `crates/<crate>`.

| Crate | Calls | Holds |
|---|---|---|
| [`sstem`](../crates/sstem/src/lib.rs) | batch, core, runtime | the CLI binary: commands, inputs, JSON contract, exit codes |
| [`sstem-batch`](../crates/sstem-batch/src/lib.rs) | core, runtime | one input at a time through one loaded model: URL fetch, sidecars, saved settings (`settings.json`); shared by the CLI and the app |
| [`sstem-core`](../crates/sstem-core/src/lib.rs) | runtime, dsp | the library other apps import: the `separate()` pipeline, presets, decode, resample, chunk loop, encode, write |
| [`sstem-runtime`](../crates/sstem-runtime/src/lib.rs) | engine | model registry, verified download cache, managed CUDA libraries, managed yt-dlp, deno and uv, [VR converter](#vr-converter), device choice, GPU lock |
| [`sstem-engine`](../crates/sstem-engine/src/lib.rs) | none | ONNX Runtime (`ort`) sessions, execution-provider choice; the only crate that names `ort` |
| [`sstem-dsp`](../crates/sstem-dsp/src/lib.rs) | none | STFT and iSTFT, windows, chunking, overlap-add, VR band split and merge; pure Rust, no I/O |

### Desktop app

[`app/`](../app/) (crate `stem-app`) is the Windows app "Stem": a Tauri window in `src-tauri/` with a React and Vite page in
`src/`. It is its own Cargo workspace with its own lockfile, so the root one still builds on Linux and macOS. It calls batch, core and runtime directly, never the CLI. How it looks is in
[`design.md`](design.md), and what each screen does for a user in [`app.md`](app.md).

Rust side, [`app/src-tauri/src`](../app/src-tauri/src/lib.rs):

- [`queue.rs`](../app/src-tauri/src/queue.rs) holds the songs, the current run and the settings behind one lock. Every
  change sends the whole [`AppState`](../app/src-tauri/src/state.rs) to the window as a `state` event.
- [`worker.rs`](../app/src-tauri/src/worker.rs) is the one thread that splits, with one `Batch` per run. A run keeps the
  settings it started with. A panic in a library fails its song only; the next song loads the model again.
- [`placement.rs`](../app/src-tauri/src/placement.rs) gives each song `<Save to>/<song>/`, or `<song> (2)` when that folder
  holds another input. Stems are written as FLAC with the batch crate's sidecar.
- [`model_download.rs`](../app/src-tauri/src/model_download.rs) fetches models one at a time and makes the worker wait for
  its turn. [`catalog.rs`](../app/src-tauri/src/catalog.rs) lists the registry under the names in `model-names.json`.
- [`stem_audio.rs`](../app/src-tauri/src/stem_audio.rs) returns the bytes of a done song's stem, by song id and stem name.
  The window never sends a path to read.
- [`export.rs`](../app/src-tauri/src/export.rs) converts or mixes the FLACs, one export at a time
  ([`export_turns.rs`](../app/src-tauri/src/export_turns.rs)).
- [`app_settings.rs`](../app/src-tauri/src/app_settings.rs) owns `app.json`, beside the CLI's `settings.json`, which the app
  never writes.
- [`cache_folder.rs`](../app/src-tauri/src/cache_folder.rs) settles the [cache](#cache) folder once, at start, and changes, opens
  and clears it. [`cache_use.rs`](../app/src-tauri/src/cache_use.rs) refuses a clear during a split, a download, an export or the
  removal of a model, and refuses those during a clear.
- [`gpu.rs`](../app/src-tauri/src/gpu.rs) reads the card for the Settings screen. It turns the memory limit, which counts from the
  whole card, into the `max_memory_mib` of a load: the limit less what the card holds at that moment.

Closing hides the window at once, cancels the run and waits up to 5 s for the worker, then up to 60 s for the file an
export is writing and up to 60 s for a clear.

The window's frame (`AppShell`), the shared parts, the tokens and the design check come from
`@ngtongsheng/design-system`, pinned to a release tag in `app/package.json`. The window has no system title bar
(`decorations: false`); the frame draws its buttons and the places that drag it.

Page, [`app/src`](../app/src/App.tsx): `api.ts` is the only file that names commands and state events. `components/`
holds the screens and the hooks that follow the backend, `design/` Stem's own parts, `player/` the Web Audio graph and its
maths. `gallery/` and `preview/` are for development and not in the build. `preview/state.json` and `catalog.json` are written by Rust tests,
so a changed shape shows in the diff.

The installer is an unsigned NSIS one for the current user, set up in
[`tauri.conf.json`](../app/src-tauri/tauri.conf.json). [`build-app.yml`](../.github/workflows/build-app.yml) builds it as one of
`dist`'s own jobs, so a release attaches it. A pull request only plans the release and builds no installer;
[`release.md`](release.md) has the proof that is run before a tag.

### Tools

Development only, in Python with uv. Never shipped.

| Folder | Holds |
|---|---|
| [`tools/reference`](../tools/reference/README.md) | PyTorch reference, golden recorder, ONNX export |
| `tools/catalog` | UVR snapshot generator and model verification |
| `tools/upscale` | spike: Apollo for "restore lossy audio", LSD and ONNX error gates, codec comparison ([report](upscale-spike.md)) |

### Scripts, workflows and other folders

| Path | Holds |
|---|---|
| `scripts/check.sh` | format, lint and tests; on Windows ends with `check-app.sh`. Run before every commit, the same script CI runs |
| `scripts/check-app.sh` | `cargo fmt`, clippy and tests in `app/src-tauri`; Biome, design check, typecheck, tests and build in `app/` |
| `scripts/audit.sh` | `pnpm audit` of the app and `cargo deny check advisories` of both Cargo workspaces |
| `scripts/smoke.sh` | builds the CLI and checks it end to end on this machine ([smoke test](smoke-test.md)) |
| `scripts/smoke-app.sh` | builds the app and opens it once, without a model |
| `scripts/gpu.sh` | runs a GPU command with the local model server stopped and restores it (Windows) |
| `scripts/install.sh` | installs the command from this checkout and gives the agent skill to the agents on the machine |
| `.github/workflows/ci.yml` | from `project-template`: `check.sh` on Linux for a push to `dev` and a pull request, on Linux, Windows and macOS for a `v*` tag; `audit.sh` on Linux |
| `.github/workflows/platforms.yml` | `check.sh` on Windows for a push to `dev` and a pull request, on Windows and macOS when started by hand |
| `.github/workflows/release.yml` | generated by `dist` from `dist-workspace.toml`: a `v*` tag builds and publishes the release, a pull request only plans it |
| `.github/workflows/build-app.yml`, `build-packaged.yml` | jobs of the release: the Stem installer, and the archives for package managers (no `managed-tools`) |
| `packaging/` | templates and renderer of the package-manager manifests |
| `skills/sstem/SKILL.md` | agent skill: how an assistant drives the CLI |
| `fixtures/` | small committed goldens and test models |

## Data and files

### Cache

The root is `SSTEM_CACHE`, else the platform's cache directory
([`cache.rs`](../crates/sstem-runtime/src/cache.rs)). In the desktop app the folder chosen in Settings comes between the two;
the CLI does not know it.

```text
models/<model id>/<file>.onnx
ort/1.31.0-base/            ort/1.31.0-cuda/
cuda/<cuda and cudnn versions>/
tools/yt-dlp/               tools/deno-<version>/
tools/uv-<version>/         tools/uv/                  uv's Python, packages and caches
tools/vr-converter-<revision>/
locks/<device>.lock         locks/<device>.queue/
```

A converted VR model is `models/<id>/<id>.onnx` with its stamp `<id>.onnx.toml`.

`sstem cache clear` empties the root. The app's "Clear cache" deletes only `models`, `ort`, `cuda` and `tools`
([`disk.rs`](../crates/sstem-runtime/src/disk.rs)), each as a whole: a folder with a loaded library in it stays, any other is
renamed to `<folder>.deleting-<digits>` and then deleted. A folder of that name is what could not be deleted; the next clear
takes it. ONNX Runtime stays loaded until the process ends, so after a split its folders go only after a restart.

### Saved settings

[`settings.rs`](../crates/sstem-batch/src/settings.rs) owns `settings.json`: named settings and the folders of the last
guided run. It lives in `SSTEM_CONFIG`, else the platform's config directory, outside the cache. A save writes a
temporary file and renames it ([`json_file.rs`](../crates/sstem-batch/src/json_file.rs)).

The desktop app keeps its own choices in `app.json` in the same folder
([`app_settings.rs`](../app/src-tauri/src/app_settings.rs)).

### Download verification

[`download.rs`](../crates/sstem-runtime/src/download.rs) writes to `<file>.part`, resumes with an HTTP range request,
checks the SHA-256 and only then renames. A mismatch deletes the partial file. Where each hash comes from:

- Models: [the registry](../crates/sstem-runtime/registry/models.toml), embedded in the binary.
- ONNX Runtime, NVIDIA wheels, deno and uv: constants in the runtime's source.
- The converter's Python packages: hashes in
  [`convert.py.lock`](../crates/sstem-runtime/converter/convert.py.lock). uv checks the Python build it downloads.
- yt-dlp changes too often to pin: the release's checksum file must be signed by the yt-dlp key embedded from
  [`keys/yt-dlp.asc`](../crates/sstem-runtime/keys/yt-dlp.asc) ([`tools.rs`](../crates/sstem-runtime/src/tools.rs)).

Library archives are unpacked into a temporary directory and renamed into place, so a directory that exists is
complete ([`archive.rs`](../crates/sstem-runtime/src/archive.rs)).

The `managed-tools` cargo feature (on by default) is what lets sstem download yt-dlp, deno and uv. Builds without it
take them from PATH.

## Adding a model

1. Check the licence of the weights first and record the evidence in [`models.md`](models.md). Without an explicit
   permissive grant the model does not ship.
2. Export the ONNX files (STFT outside the graph) and record a reference with
   [`tools/reference`](../tools/reference/README.md).
3. Add the entry to [`registry/models.toml`](../crates/sstem-runtime/registry/models.toml): id, preset, `arch`,
   the two stem names (model output first), licence, source, status, chunk parameters, and per file the URL, size,
   SHA-256 and measured `vram_per_chunk_mib`.
4. For a new architecture, add its `ChunkParams` variant in
   [`registry.rs`](../crates/sstem-runtime/src/registry.rs), its maths in
   [`scheme.rs`](../crates/sstem-core/src/scheme.rs) and any transform in
   [`sstem-dsp`](../crates/sstem-dsp/src/lib.rs).
5. Add parity tests to [`real_models.rs`](../crates/sstem-core/tests/real_models.rs), measure SDR with
   `eval_musdb.py` and raise the registry `status`.
6. Stage the files with `stage_hf.py` (publishing is a manual step), then update the preset tables in the README and
   the [agent skill](../skills/sstem/SKILL.md).

## Tests and assets

`bash scripts/check.sh` runs format, lint and tests, and on Windows the app's checks; CI runs the same script. Small synthetic goldens are committed in
`fixtures/golden/`. Tests that need model weights or real audio are ignored by default and read `SSTEM_SCRATCH`
(default `scratch/`). `bash scripts/smoke.sh` checks a machine end to end ([`smoke-test.md`](smoke-test.md)).
