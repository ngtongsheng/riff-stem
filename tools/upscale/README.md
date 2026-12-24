# tools/upscale

Dev-only Python (uv). A spike: should sstem offer "restore lossy audio" with Apollo? The answer goes to
`docs/upscale-spike.md`. Never shipped; nothing here is part of the CLI or the app.

## Run
From the repo root, never `cd` first. In git-bash on the Windows desktop (`env -u PYTHONPATH`: the system Python leaks
`PYTHONPATH`). Point `SSTEM_SCRATCH` at the main checkout so output survives a worktree; unset, it is `<repo>/scratch`.
Needs ffmpeg (with `libmp3lame`, `libopus`, `libsoxr`) on `PATH`.

```bash
export SSTEM_SCRATCH=C:/Users/PC/projects/sstem/scratch
run="env -u PYTHONPATH uv run --project tools/upscale python tools/upscale/"
env -u PYTHONPATH uv run --project tools/upscale python -m unittest discover -s tools/upscale
${run}clips.py
${run}compare_codecs.py
${run}fetch.py
bash C:/Users/PC/projects/sstem/scripts/gpu.sh ${run}restore.py --device cuda
${run}score_lsd.py
```

GPU commands go through `scripts/gpu.sh` of the main checkout (one lock for all sessions), and only while no other
session uses the local model server: it stops that server for the run.

| Script | Writes (under `scratch/upscale/`) |
|---|---|
| `clips.py` | `clips/NN.original.wav`, per codec `NN.<codec>.<m4a,mp3,opus>` and the decoded, aligned `NN.<codec>.wav`; `clips.json` |
| `compare_codecs.py` | `codecs.json`; prints the AAC against Opus table |
| `spectra.py` | nothing: STFT/iSTFT, log-spectral distance, band levels |
| `fetch.py` | `apollo/` (code at the pinned commit) and `weights/`; checks commit, size, sha256. A rerun does nothing |
| `apollo_model.py` | nothing: builds Apollo and loads the weights with `weights_only=True` |
| `restore.py` | `restored/<codec>/NN.{wav,npy}` and `restored/restore.json` (setting, versions) |
| `score_lsd.py` | `lsd.json`, `lsd.md`; prints the table and the gate per codec |

- Clips: tracks shuffled with a fixed seed; in each, the 10 s with the most 10 to 20 kHz energy. A track without treble
  above 16 kHz is left out (`clips.json` says why). Files are 12 s; the 1 s margins are never scored.
- `sha256` in `clips.json` covers the samples, not the file: a float WAV header carries its write time.
- Restore: 6 s chunks, 1 s overlap, 1 s pad, batch 1, float32, TF32 off, through upstream's `run_model`.
- LSD gate: 10 to 20 kHz, floor -80 dB, mean over the 20 clips at least 20% better than lossy for `aac-128` and
  `mp3-128`; `opus-128` is information only. The other columns never decide.
- Table: `level` is codec minus original in dB (negative: energy lost). `cutoff` is the frequency above which the codec
  stays more than 20 dB below the original (22.05: nowhere), median over the clips.

## Data and licences
- Audio: MUSDB18-HQ test set in `scratch/musdb18hq/test`. Educational, non-commercial use only: audio is never
  committed, published or uploaded. Track names and numbers may appear in the report.
- Apollo (`github.com/JusperLee/Apollo`, weights `JusperLee/Apollo`) is CC BY-SA 4.0. Its code is cloned into scratch and
  never copied into this MIT/Apache repo; weights and converted ONNX stay in scratch.
