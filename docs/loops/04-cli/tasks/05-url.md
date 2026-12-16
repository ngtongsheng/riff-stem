---
tier: standard
why: wires an existing runtime API into the input path; naming rule given
depends: [04]
---
# 05 URL inputs via yt-dlp
## Goal
`riff-stem separate https://...` streams audio through yt-dlp, names outputs from the title and reports `source`.
## Context
- Decisions P19, D7, D9, D10 in `docs/loops/04-cli/loop.md`.
- Runtime: `YtDlp::resolve(cache, override_path, events)` once per run (lazily, first URL), `YtDlp::open(url, events)`
  returns `(SourceMeta {url, title, duration}, impl Read)`; read all bytes, then `riff_stem_core::audio::load_bytes`
  (`crates/riff-stem-runtime/src/source.rs`). Source failures are kind `Source` (exit 6).
- Tests go through the `Backend` seam with a fake source (no network, no real yt-dlp).
## Files to touch
- `crates/riff-stem/src/{inputs.rs, separate_cmd.rs, backend.rs, sanitize.rs}`, `crates/riff-stem/tests/separate.rs`
## Steps
1. `sanitize.rs`: D10 rule, unit tested (reserved names, illegal chars, length, empty).
2. URL variant: resolve once, open, hash bytes for the sidecar, base name from the title, `source` in the result.
3. One `#[ignore]` test runs the real binary on a short Creative Commons URL (pick one, note it in the test).
## Acceptance
- `bash scripts/check.sh` passes.
- Tests: fake source titled `a/b: c?` writes `a_b_ c_.vocals.wav` and the result has `source.title`; a fake
  source failure is exit 6 for that input and the batch continues; two URLs resolve yt-dlp once.
## Out of scope
Playlists, own download code.
