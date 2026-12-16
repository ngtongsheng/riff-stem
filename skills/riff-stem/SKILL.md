---
name: riff-stem
description: Split a song into vocals and instrumental stems with the riff-stem CLI. Use when asked to separate, isolate or remove vocals, or to make a backing or karaoke track, from an audio file or a YouTube link.
---

# riff-stem

Pass `--json` on every call: stdout is then exactly one JSON object and stderr is NDJSON events.

## Commands

| Task | Command |
|---|---|
| Split a file | `riff-stem --json separate song.mp3 --out stems` |
| Split many, one model load | `riff-stem --json separate "album/*.flac" --out stems` (quote the glob; riff-stem expands it) |
| Split a YouTube link | `riff-stem --json separate "https://..." --out stems` (page links; download a direct audio-file URL first) |
| Split stdin | `riff-stem --json separate - --out stems < song.wav` (outputs are named `stdin.*`) |
| One stem only | add `--stems vocals` or `--stems instrumental` |
| FLAC instead of WAV | add `--format flac` |
| Pin the device or precision | `--device auto\|cuda\|coreml\|cpu`, `--precision auto\|fp32\|fp16` |
| Models: list, download, remove | `riff-stem --json models list`, `models pull best`, `models rm <id>` |
| GPU, pending downloads, tools | `riff-stem --json doctor` |
| Cache: locate, empty | `riff-stem --json cache dir`, `cache clear` (deletes models and libraries, no prompt) |

`--preset` takes a preset or model id from `models list`. Both presets output `vocals` and `instrumental`:

- `best` (default): Mel-Band Roformer, highest quality.
- `fast`: MDX-Net, much smaller download and less GPU memory, lower quality.

There is no lead/backing-vocal (karaoke) model; for a karaoke track use the `instrumental` stem. Model licences:
`docs/models.md` in the riff-stem repo. Other flags: `--force`, `--max-memory <MIB>`, `--yt-dlp <PATH>`; see
`riff-stem separate --help`.

The first uncached run downloads the model and, on NVIDIA, about 1.4 GB of GPU libraries. Allow for it in your timeout.

## Reading stdout

```json
{"schema_version": "1.0.0", "command": "separate", "status": "partial", "results": [
  {"input": "a.mp3", "status": "ok", "cached": false, "model": "mel-roformer-vocals", "device": "cuda", "precision": "fp16",
   "stems": [{"name": "vocals", "path": "stems/a.vocals.wav"}, {"name": "instrumental", "path": "stems/a.instrumental.wav"}],
   "sidecar": "stems/a.riff-stem.json"},
  {"input": "b.mp3", "status": "failed", "cached": false, "stems": [],
   "error": {"code": 2, "kind": "input", "message": "..."}}
]}
```

- Branch on the top-level `status` (`ok`, `partial`, `failed`), then on each result's `status` and `error.kind`.
- Take output paths from `stems[].path`; names can be sanitised or suffixed.
- `device` and `precision` are present only when the model ran for that input; cached results omit them.
- URL results add `source` with `url`, `title` and, when known, `duration` in seconds.
- A run that fails before its command starts (bad flags) prints `"command": "error"` with a top-level `error`.

## Reading stderr

One object per line, keyed by `event`. `input` is an index into `results`.

- `{"event":"download","what":...,"done":bytes,"total":bytes}`
- `{"event":"queued","position":n}`: another run holds the device; keep waiting.
- `{"event":"fallback","from":...,"to":...,"reason":...}`: a device failed and the next one is tried; CPU is much slower.
- `{"event":"progress","input":0,"fraction":0.42,"eta_seconds":12.5}`
- `{"event":"done","input":0,"status":"ok"}`

## Exit codes and retries

| Code | Meaning | Next |
|---|---|---|
| 0 | success | read the stems |
| 1 | internal error, or a cache file held by another run | `in_use`: wait, retry. `internal`: report the message |
| 2 | bad input or flags | fix the call; the same call fails again |
| 3 | download failed | retry the same call |
| 4 | the forced `--device` cannot be used | retry with `--device auto` |
| 5 | out of memory | retry with a lower `--max-memory`, or `--device cpu` |
| 6 | the URL source failed | check the link is public and playable, then retry once |
| 7 | some inputs of a batch failed | handle the failed results; the ok ones are done |
| 8 | an output file could not be written | fix or change `--out`, retry |
| 130 | cancelled | retry if still wanted |

## Idempotency

Retrying the same `separate` call is safe: an input whose stems exist and whose content and options match the sidecar
returns at once with `"cached": true`, so only unfinished inputs run again. A URL is downloaded again to compare it.
`--force` separates again regardless.

## Schema

`riff-stem describe` prints the JSON Schema of every stdout object and event, plus the exit codes. Use it for any field
not shown here.
