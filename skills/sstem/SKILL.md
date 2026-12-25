---
name: sstem
description: Split a song into vocals and instrumental stems with the sstem CLI. Use when asked to separate, isolate or remove vocals, or to make a backing track or instrumental, from an audio file or a YouTube link.
---

# sstem

## When to use

To split a local audio file, stdin or a link into stems, and to list, download or remove the models that do it.

## Commands

Pass `--json` on every call: stdout is then exactly one JSON object and stderr is NDJSON events.

| Task | Command |
|---|---|
| Split a file | `sstem --json separate song.mp3 --out stems` |
| Split many, one model load | `sstem --json separate "album/*.flac" --out stems` (quote the glob; sstem expands it) |
| Split a YouTube link | `sstem --json separate "https://..." --out stems` (page links; download a direct audio-file URL first) |
| Split stdin | `sstem --json separate - --out stems < song.wav` (outputs are named `stdin.*`) |
| One stem only | add `--stems vocals` or `--stems instrumental` |
| FLAC, MP3 (320 kbps) or M4A (AAC 256 kbps) instead of WAV | add `--format flac`, `--format mp3` or `--format m4a` |
| Try a model or setting on 30 s | add `--sample` (middle of the track; outputs are `<name>.sample.<stem>.<ext>`) |
| Pick a model by id | add `--model <id>` (not together with `--preset`) |
| MDX-Net settings | add `--overlap <0 to 0.99>` (model default 0.25), `--denoise` (twice the model time) |
| VR settings | add `--window <320\|512\|1024>` (320), `--aggression <-100 to 100>` (5), `--tta` (twice the model time), `--post-process` |
| Pin the device or precision | `--device auto\|cuda\|coreml\|cpu`, `--precision auto\|fp32\|fp16` |
| Use settings the user saved | add `--settings <NAME>`, only when the user names one (unknown name: exit code 2) |
| Save settings for the user | add `--save-as <NAME>`, only when the user asks (replaces that name) |
| Models: list, download, remove | `sstem --json models list`, `models pull best`, `models rm <id>` |
| Also list unsupported models | `sstem --json models list --all` |
| GPU, pending downloads, tools | `sstem --json doctor` |
| Cache: locate, empty | `sstem --json cache dir`, `cache clear` (deletes models and libraries, no prompt) |

With `--settings`, a flag you pass wins over the saved value, and `--model` or `--preset` also drops the saved stems
and method settings. Without `--settings`, saved settings are never applied.

`--preset` takes a preset or model id from `models list`. Both presets output `vocals` and `instrumental`:

- `best` (default): Mel-Band Roformer, highest quality.
- `fast`: MDX-Net, much smaller download and less GPU memory, lower quality.

### Other models

Use a preset unless the user names a model or needs other stems. Otherwise list them with
`sstem --json models list` and pass the `id` to `--model`.

- Each entry has `id`, `arch`, `stems`, `licence`, `status` and `supported`. `--stems` takes only names from `stems`
  (such as `no_reverb` or `drums`).
- Besides the presets there are UVR models (`preset` `""`): MDX-Net (`arch` `mdx-net`), for example
  `UVR-MDX-NET-Voc_FT` (vocals), `Reverb_HQ_By_FoxJoy` (reverb removal) and `kuielab_a_drums`, and VR Architecture
  (`arch` `vr`). They are fp32 only, so do not pass `--precision fp16`.
- `--overlap` and `--denoise` work with `mdx-net` models only; `--window`, `--aggression`, `--tta` and `--post-process`
  with `vr` models only. On any other model they fail with exit code 2.
- `supported: false` (seen with `--all`) cannot run.
- Neither preset splits lead from backing vocals. The `UVR_MDXNET_KARA` and `UVR_MDXNET_KARA_2` karaoke models are
  meant to keep backing vocals in the instrumental; sstem has not measured how well.

#### When to pick a VR model

| The user wants | `--model` | Keep with `--stems` |
|---|---|---|
| Karaoke that may keep backing vocals | `6_HP-Karaoke-UVR` or `5_HP-Karaoke-UVR` | `instrumental` |
| Echo removed | `UVR-De-Echo-Normal`; `UVR-De-Echo-Aggressive` for strong echo | `no_echo` |
| Echo and reverb removed | `UVR-DeEcho-DeReverb` | `no_reverb` |
| Noise removed | `UVR-DeNoise`; `UVR-DeNoise-Lite` is smaller and faster | `no_noise` |

sstem has not measured how well these separate; offer `--sample` first. Start with the default settings and change them
only when the user asks or the result is not good enough.

The first run of a VR model converts it on this machine: the first time it also fetches uv, Python and PyTorch (about
210 MB, 850 MB on disk), then the model (18 to 550 MB). Allow several minutes in your timeout. Later runs skip this.

Licence details: `docs/models.md` in the sstem repo. Other flags: `--force`, `--max-memory <MIB>`, `--yt-dlp <PATH>`; see
`sstem separate --help`.

The first uncached run downloads the model and, on NVIDIA, about 1.4 GB of GPU libraries. Allow for it in your timeout.

`sstem --json models pull <id>` fetches all of it ahead of time: the model (converted if it is a VR model), the
libraries of the device `auto` picks here, and ffmpeg when PATH has none. After it, `separate` with that model on
that device needs no network for local files. Running it again downloads nothing. It reports the same `download` and
`convert` events as `separate`.

### Reading stdout

```json
{"schema_version": "1.2.0", "command": "separate", "status": "partial", "results": [
  {"input": "a.mp3", "status": "ok", "cached": false, "model": "mel-roformer-vocals", "device": "cuda", "precision": "fp16",
   "stems": [{"name": "vocals", "path": "stems/a.vocals.wav"}, {"name": "instrumental", "path": "stems/a.instrumental.wav"}],
   "sidecar": "stems/a.sstem.json"},
  {"input": "b.mp3", "status": "failed", "cached": false, "stems": [],
   "error": {"code": 2, "kind": "input", "message": "..."}}
]}
```

- Branch on the top-level `status` (`ok`, `partial`, `failed`), then on each result's `status` and `error.kind`.
- Take output paths from `stems[].path`; names can be sanitised or suffixed.
- `device` and `precision` are present only when the model ran for that input; cached results omit them.
- URL results add `source` with `url`, `title` and, when known, `duration` in seconds.

### Reading stderr

One object per line, keyed by `event`. `input` is an index into `results`.

- `{"event":"download","what":...,"done":bytes,"total":bytes}`
- `{"event":"convert","what":...,"done":false}`, then `done: true`: a VR model is being converted to ONNX; keep waiting.
- `{"event":"queued","position":n}`: another run holds the device; keep waiting.
- `{"event":"fallback","from":...,"to":...,"reason":...}`: a device failed and the next one is tried; CPU is much slower.
- `{"event":"progress","input":0,"fraction":0.42,"eta_seconds":12.5}`
- `{"event":"done","input":0,"status":"ok"}`

### Idempotency

Retrying the same `separate` call is safe: an input whose stems exist and whose content and options match the sidecar
returns at once with `"cached": true`, so only unfinished inputs run again. A URL is downloaded again to compare it.
`--force` separates again regardless.

### Schema

`sstem describe` prints the JSON Schema of every stdout object and event, plus the exit codes. Use it for any field
not shown here.

## Safety rules

- Always pass a command and flags. Bare `sstem` asks questions, which is for a person at a terminal; without a terminal
  or with `--json` it exits 2.
- UVR models have licence `unknown`. Tell the user before using one for anything they will publish or sell.
- `sstem cache clear` deletes all downloaded models and libraries without asking. Run it only when the user asks.
- Pass `--save-as` and `--settings` only when the user asks for them.

## Errors

sstem does not use the usual error form of command-line tools (a word in `error.code`, nothing else on stdout):
`error.code` is a number, the word is in `error.kind`, and the `error` sits inside sstem's own report.

- A failed input of `separate` has its `error` in its entry of `results`.
- A run that fails before its command starts (bad flags) prints `"command": "error"` with a top-level `error`.
- `kind` is `input`, `download`, `device_forced`, `out_of_memory`, `source`, `output`, `cancelled`, `in_use` or `internal`.
- There is no `SSTEM_HOME`: `SSTEM_CACHE` sets the cache folder (models and libraries) and `SSTEM_CONFIG` the folder of
  `settings.json`.

### Exit codes and retries

| Code | Meaning | Next |
|---|---|---|
| 0 | success | read the stems |
| 1 | internal error, or a cache file held by another run | `in_use`: wait, retry. `internal`: report the message |
| 2 | bad input or flags | fix the call; the same call fails again |
| 3 | download or VR model conversion failed | retry the same call once; then report the message |
| 4 | the forced `--device` cannot be used | retry with `--device auto` |
| 5 | out of memory | retry with a lower `--max-memory`, or `--device cpu` |
| 6 | the URL source failed | check the link is public and playable, then retry once |
| 7 | some inputs of a batch failed | handle the failed results; the ok ones are done |
| 8 | an output file could not be written | fix or change `--out`, retry |
| 130 | cancelled | retry if still wanted |
