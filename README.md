# riff-stem

Agent-first command-line stem separation in Rust. Split a song, a YouTube link or stdin into vocals and
instrumental with one command. riff-stem downloads and manages its own models, GPU libraries and yt-dlp; you only
need a GPU driver.

Status: v0.1 in progress (plan in `~/friday/docs/8-riff-stem/programs/1-v0-1/program.md`). The CLI works from source and is verified on
Windows with CUDA. There are no release binaries yet, and the model weights are not uploaded yet (a release
gate), so a fresh machine cannot download the default model.

Presets (`--preset` takes a preset or a model id from `riff-stem models list`):

- `best` (default): Mel-Band Roformer (`mel-roformer-vocals`), vocals and instrumental, highest quality.
- `fast`: MDX-Net (`mdx-kuielab-a-vocals`), vocals and instrumental, much smaller download and less GPU memory.

Sources, licences and attribution per model: [`docs/models.md`](docs/models.md).

```sh
cargo build --release -p riff-stem
target/release/riff-stem separate song.mp3 --out stems
```

## For agents

[`skills/riff-stem/SKILL.md`](skills/riff-stem/SKILL.md) is a ready-made agent skill: commands, output parsing, exit
codes and retry rules. In short:

- `--json` (or a non-TTY) gives one JSON object on stdout and NDJSON events on stderr.
- Exit codes are stable and typed; `riff-stem describe` prints them with the JSON Schema of every output.
- Reruns are idempotent: finished inputs come back with `"cached": true`.

## Licence

MIT OR Apache-2.0. Model weights carry their own licences, listed per model.
