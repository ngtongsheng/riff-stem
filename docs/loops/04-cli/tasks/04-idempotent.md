---
tier: standard
why: one well-specified feature over the separate command
depends: [03]
---
# 04 Idempotent outputs (sidecar, `--force`)
## Goal
A rerun with the same input and options skips separation and reports `cached: true`; `--force` reruns.
## Context
- Decisions P14, D8, D9 in `docs/loops/04-cli/loop.md`. Core writes stems through `.part` + rename (L2 D5).
- `sha2` for the input hash (stream files in 1 MiB blocks; stdin/URL bytes are already in memory).
## Files to touch
- `crates/riff-stem/src/{sidecar.rs, separate_cmd.rs}`, `crates/riff-stem/tests/separate.rs`
## Steps
1. `sidecar.rs`: key struct (serde), read/write (`.part` + rename), `matches(requested)` incl. `auto` precision rule.
2. In `separate_cmd`: check before loading the model; a fully cached batch never calls `Backend::load`.
## Acceptance
- `bash scripts/check.sh` passes.
- Tests: second run reports `cached: true` and the fake backend's load count stays 0; changing `--format`,
  `--stems` or the input bytes reruns; deleting one stem file reruns; `--force` reruns; a renamed copy of the same
  input into the same base name hits the cache.
## Out of scope
Cache eviction, cross-directory dedupe.
