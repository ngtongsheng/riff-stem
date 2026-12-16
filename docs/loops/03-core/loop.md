# Loop 03: Separation library
Program: 01-v0-1
Orchestrator: frontier
## Goal
New crate `riff-stem-core`: decode any common audio (symphonia, ffmpeg fallback), resample to 44.1 kHz stereo,
separate with the Roformer or MDX-Net chunk scheme through `riff-stem-runtime`, pipelined CPU STFT/iSTFT around the
model, OOM half-batch retry, progress + cancel, WAV/FLAC output, P20 API for riff-sing. Done = `bash scripts/check.sh`
passes and, on the Windows RTX desktop, ignored tests show core's output matches the references (bars in #07) and
core's warm fp16 CUDA time is no slower than the spike's.

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P2 | Layers dsp, engine, runtime, core, cli. Core calls runtime (engine types via runtime re-exports) and uses `riff-stem-dsp` directly: dsp is a pure leaf library, not a call layer | see program; L1 spike already composed dsp + engine | core calling engine directly |
| P3 | Only `riff-stem-engine` names `ort` | see program | |
| P5 | `fast` preset = MDX-Net `UVR-MDX-NET-Voc_FT`; L2 builds the scheme, L5 ships the model (licence rule) | see program | |
| P7 | GPU default fp16, CPU fp32 (runtime already does this) | see program | |
| P14 | Output names `<out>/<input-stem>.<stem>.<ext>`; sidecar/idempotency is L4 | see program | |
| P15 | STFT of batch N+1 and iSTFT of batch N-1 overlap the model call on batch N; OOM retries with half batch, then error kind OutOfMemory (exit 5 in L4) | see program | |
| P18 | symphonia (all features) decode, rubato resample to 44.1 kHz, hound WAV, pure-Rust FLAC encoder or FLAC moves to backlog (logged); ffmpeg only if already on PATH, else Input error | see program | managed ffmpeg |
| P20 | `separate(input, out_dir, opts, progress: &mut dyn FnMut(f64), cancel: &CancellationToken) -> Result<Stems>` plus a PCM-buffer variant | see program | |
| P24 | Edition 2024, `unsafe_code = "forbid"`, `thiserror`; read resolved crate docs before use | see program | |
| P25 | `bash scripts/check.sh` before every commit | see program | |
| P26 | `loop/03-core` worktree, merge into `dev`, push `dev`; never push `main` | see program | |
| P30 | No dialogs or tokens; temp dirs; real-model and network tests `#[ignore]` and skip with a note when assets are absent | see program | |
| P33 | No DirectML: `auto` = CUDA > CoreML > CPU | see program | |
| D1 | Shared scratch: `RIFF_STEM_SCRATCH` env (default `<repo>/scratch`) is honoured by every `tools/reference` script and by core's ignored tests. Executors set it to `C:/Users/PC/projects/riff-stem/scratch` (main checkout, gitignored) so model-sized assets survive worktree cleanup and L5 can reuse them. `scripts/gpu.sh` and `spike-run.sh` stay on `<repo>/scratch` | default; L1's scratch was lost with its worktree; L5 needs the same assets and MUSDB18-HQ | symlink/junction into the worktree (rm through a junction deletes the target) |
| D2 | New crates allowed (read resolved docs first): `symphonia` (features `all`), `rubato`, `hound`, `flacenc`, `ndarray` (already the engine's API type), `tempfile` (dev). Threads and channels from std (`thread::scope`, `mpsc::sync_channel`). Anything else needs a `decision` log line | default; P18 names them | crossbeam, rayon, tokio |
| D3 | Audio model inside core: planar stereo f32 at 44.1 kHz. Mono is duplicated; more than 2 channels keep the first two (logged in `docs/decisions.md`). Outputs stay at 44.1 kHz (audio-separator also loads at 44.1 kHz) | default; matches the reference | resample back to input rate |
| D4 | Stream inputs (stdin, yt-dlp) are read fully into memory, then decoded from a seekable buffer, so the ffmpeg fallback can be fed the same bytes. Files are decoded from the path | default; songs are MBs | streaming decode |
| D5 | Output WAV = 32-bit float; FLAC = 24-bit integer (FLAC has no float). Each stem is written to `<name>.part` and renamed, so a cancelled or failed run leaves no half file | default; float avoids clip/dither choices; atomic outputs help L4 idempotency | 16-bit WAV |
| D6 | Pipeline maths mirror audio-separator 0.49.1 per arch (ported from the installed source, not memory): mix peak-normalised to 0.9 only above 0.9; short input zero-padded to one chunk and trimmed (docs/decisions.md L1 #06); second stem = mix - first stem; each stem normalised again. MDX specifics (compensate, trim/padding, window, overlap 0.25, denoise off) come from `mdx_separator.py` and are recorded by #02 | the parity bars need the same maths | own scheme |
| D7 | Registry chunk params become per-arch: Roformer (`mel-band-roformer`, later `bs-roformer`) keeps `n_fft, hop, dim_t, num_overlap`; `mdx-net` adds the fields #02 records (at least `n_fft, hop, dim_f, dim_t, compensate`). The existing manifest parses unchanged; a wrong field set for the arch is a manifest error. No MDX entry is shipped in L2 (L5 adds it; it needs this schema) | default; L5 owns the zoo | optional fields on one struct |
| D8 | Engine classifies ORT out-of-memory failures (`Error::OutOfMemory`, by ORT message text such as "Failed to allocate memory" / "out of memory"; strings from a real failure in #07). Runtime re-exports the engine `Error`. Core's retry: a batch that OOMs is split in halves and rerun, later batches use the half size; batch 1 OOM = kind OutOfMemory | default; only the engine names ort | parsing in core |
| D9 | Core API: `Separator::load(opts, events: &mut dyn FnMut(runtime::Event))` loads one model for many inputs (P13); `separate_file`, `separate_pcm` and `write_stems(stems, out_dir, base_name, format)` on it; free fn `separate()` = load (events dropped) + `separate_file` (P20 shape). Options: model (preset or id, default `best`), device (`DeviceRequest`), precision, `max_memory_mib`, stems filter (unknown stem = Input error), format, cache (None = `Cache::from_env()`) | default; L4 maps events to NDJSON and names URL outputs from the title | one-shot API only |
| D10 | `CancellationToken` is core's own type (`Arc<AtomicBool>`, `cancel()`, `is_cancelled()`, Clone), checked before load, after load and between batches; error kind Cancelled. Progress = fraction of chunks done, 0.0 to 1.0, called after each batch and once with 1.0 | default; no tokio in a sync library; riff-sing adapter maps its token | tokio-util token |
| D11 | Core `ErrorKind` = runtime kinds (Input, Download, DeviceForced, Source) + OutOfMemory, Cancelled, Output (write failure). L4 maps Cancelled and Output to exit codes | default; P12 has no code for them yet | |
| D12 | `tools/spike` stays as is (owner's `spike-run.sh linux/macos` rows need it); the debt row is updated to "delete after L6's Mac row" | default; smallest change | rewire spike onto core |
| Preflight | none new: program preflight covers cargo, uv, check.sh, gpu.sh, push dev, worktrees. Reference scripts download MUSDB previews and audio-separator models (dev-time, no tokens) | | |

## Tasks
| # | Task | Status | Depends | Tier |
|---|---|---|---|---|
| 01 | Shared scratch + regenerate reference assets | done | | standard |
| 02 | MDX-Net reference + scaled goldens | done | 01 | standard |
| 03 | dsp: staged chunk API + MDX scheme | done | 02 | frontier |
| 04 | core audio I/O: decode, resample, WAV/FLAC | done | | standard |
| 05 | Registry per-arch params + engine OOM error | done | 02 | standard |
| 06 | core separation pipeline + P20 API | done | 03, 04, 05 | frontier |
| 07 | Real-model parity, OOM retry, benchmark | done | 01, 06 | standard |

## Owner actions
- None required. CI stays blocked by Actions billing (program owner action); local `bash scripts/check.sh` is the check.

## Log
<!-- one line per event: YYYY-MM-DD · #NN · result · next -->
2026-12-16 · loop · planned · #01
2026-12-16 · #01 · in-progress · claude-subagent standard
2026-12-16 · #01 · done · acceptance verified
2026-12-16 · #01 · decision · goldens.py writes LF (newline="\n") · Windows CRLF broke byte-identical fixtures
2026-12-16 · #01 · decision · verify.json file path relative to scratch parent when scratch is outside repo · relative_to(REPO) failed
2026-12-16 · #01 · usage stale · 18 min · tier standard · runner claude-subagent
2026-12-16 · #02 · in-progress · claude-subagent standard
2026-12-16 · #02 · done · acceptance verified
2026-12-16 · #02 · decision · extra pipeline_* golden (peak 1.4 short input) and separate record_mdx.py; SNR capped at 300 dB in JSON · pins peak/compensate quirks
2026-12-16 · #02 · note · Voc_FT weights licence unclear (TRvlvr/model_repo has none); L5 must find a grant before shipping
2026-12-16 · #02 · note · paused by 5h usage limit 05:55-09:31
2026-12-16 · #02 · usage stale · 7 min · tier standard · runner claude-subagent
2026-12-16 · #03 · in-progress · claude-subagent frontier
2026-12-16 · #03 · done · acceptance verified
2026-12-16 · #03 · decision · ChunkScheme enum {Roformer, Mdx} with Analyser/Synthesiser stages over index ranges; Chunker::step moved to Roformer::step/Mdx::step; spike updated for SpecChunk::from_vec · staged API for #06 pipeline
2026-12-16 · #03 · decision · MDX pipeline_* goldens (peak, compensate, second stem) left to core #06 per D6 · that maths is core's
2026-12-16 · #03 · usage stale · 6 min · tier frontier · runner claude-subagent
2026-12-16 · #04 · in-progress · claude-subagent standard
2026-12-16 · #04 · done · acceptance verified
2026-12-16 · #04 · decision · rubato delay compensated by leading zero pad; flacenc STREAMINFO min block size patched; ffmpeg fallback downmixes via -ac 2; hound as dev-dep; mono fixture 0.5 s · logged in docs/decisions.md
2026-12-16 · #04 · note · golden budget read per set as the task files say (core 296K, dsp 284K, mdx 224K = 804K total); AGENTS.md says < 300 KB total, owner may want the wording aligned
2026-12-16 · #04 · usage stale · 8 min · tier standard · runner claude-subagent
2026-12-16 · #05 · in-progress · claude-subagent standard
2026-12-16 · #05 · done · acceptance verified
2026-12-16 · #05 · decision · MdxChunk adds overlap (6 required fields); arches limited to mel-band-roformer and mdx-net; classifier also matches bad_alloc; tiny test manifest arch set to mel-band-roformer · DSP needs overlap; unknown arch is now a manifest error
2026-12-16 · #05 · usage stale · 3 min · tier standard · runner claude-subagent
2026-12-16 · #06 · in-progress · claude-subagent frontier
2026-12-16 · #06 · done · acceptance verified
2026-12-16 · #06 · decision · non-OOM model failure = kind Input; halved batch rounds up and sticks for later inputs; non-two-stem model and empty stems filter = Input; extra API Separator::load_on, with_network + public Network trait for tests; tiny.onnx sha hard-coded in test · defaults, no D11 kind for model failure
2026-12-16 · #06 · note · Separator does not expose chosen device/precision/fallbacks yet; L4 JSON will need them
2026-12-16 · #06 · usage stale · 8 min · tier frontier · runner claude-subagent
2026-12-16 · #07 · in-progress · claude-subagent standard
2026-12-16 · #07 · done · acceptance verified
2026-12-16 · #07 · decision · Voc_FT reference = ref/mdx-cpu/file-pipeline (audio-separator file path); separate_numpy output differs by constant 0.907 vocals scale · core mirrors the file path (P14, D6)
2026-12-16 · #07 · decision · CUDA arena capped at free VRAM minus 1024 MiB (unbounded arena broke the CUDA context on OOM); engine preloads cudnn_engines* (Voc_FT failed without); OOM classifier matches "is smaller than requested bytes" · real bugs found by the parity run
2026-12-16 · #07 · result · Mel CPU 92.95/97.55 dB, CUDA fp32 92.94/97.54, fp16 48.17/52.77; Voc_FT CPU+CUDA 70.45/74.89; warm fp16 3.16 s (limit 3.73), fp32 6.45 s (limit 7.40); Voc_FT 2252 MiB VRAM per chunk for L5
2026-12-16 · #07 · usage stale · 24 min · tier standard · runner claude-subagent
2026-12-16 · vault · C:/Users/PC/vault/sessions/riff-stem/2026-12-16-loop-03-core.md
2026-12-16 · loop · merged to dev
