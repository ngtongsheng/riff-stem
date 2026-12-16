---
tier: standard
why: scripted batch eval with long background GPU runs; metric already defined
depends: [07]
---
# 08 SDR on MUSDB18-HQ (owner download first)
## Goal
Every shipped vocals model has MUSDB18-HQ test-set SDR in `[model.quality]` and status `quality-evaluated`; fp16
loss rechecked (D5).
## Context
- Owner gate: first check `ls C:/Users/PC/projects/riff-stem/scratch/musdb18hq/test | wc -l` prints 50 and each
  track has `mixture.wav`, `vocals.wav`, `drums.wav`, `bass.wav`, `other.wav`. If not: set status
  `blocked: needs owner (MUSDB18-HQ download, loop.md Owner actions)` and stop; do nothing else.
- D7, D8, D9, D11, P21. Metric code: `tools/reference/metrics.py` (`snr_db`; D4 formula). Cache seeding from
  scratch by sha256: see `crates/riff-stem/tests/real_model.rs` (L4 D15). The dataset is research-only: nothing
  from it leaves `scratch/`.
- Karaoke models: no lead/backing ground truth; they stay `runtime-tested` and `docs/models.md` says why.
## Files to touch
- `tools/reference/eval_musdb.py` (new), `tools/reference/README.md`, `registry/models.toml`, `docs/models.md`
## Steps
1. `cargo build --release -p riff-stem`. `eval_musdb.py --model <id> --precision <p>`: seed a cache under
   `scratch/musdb-eval/cache`, run the binary per track per D9 (`--json`, check `status: ok`, device CUDA), score
   vocals and instrumental (drums+bass+other) per D8, write `scratch/musdb-eval/<id>/<p>/scores.json` (per track,
   median, mean, wall time). Resume by skipping tracks with outputs.
2. Run for each vocals model x each shipped precision, in the background through
   `bash scripts/gpu.sh env -u PYTHONPATH uv run --project tools/reference python tools/reference/eval_musdb.py ...`,
   logs in `scratch/logs/`.
3. fp16 median vocals SDR loss >= 0.1 dB vs fp32 for a model: remove its fp16 files entry, log.
4. Write `[model.quality]` (precision = the one `auto` uses on CUDA) and status `quality-evaluated`; table in
   `docs/models.md` (median, mean, per precision).
## Acceptance
- Every vocals model has `scores.json` for each precision with 50 tracks.
- `bash scripts/check.sh` passes (manifest validation from #06).
## Out of scope
museval, train set, CPU runs.
