---
tier: standard
why: thin commands over existing runtime APIs, contract types already set
depends: [01]
---
# 02 `models list|pull|rm` + `doctor`
## Goal
`riff-stem models list|pull|rm` and `riff-stem doctor` work in JSON and human modes.
## Context
- Decisions D3, D4, D6, D11, D12 in `docs/loops/04-cli/loop.md`. Contract types live in `crates/riff-stem/src/contract.rs` (#01); add fields only with a fixture update and a `SCHEMA_VERSION` bump if #01 already shipped the type.
- Runtime: `riff_stem_runtime::models::{list, pull, rm, path}`, `Registry::embedded()`, `probe(cache)` / `Probe`
  (`crates/riff-stem-runtime/src/{models.rs, load.rs}`), `gpu::Nvidia`, `plan::default_precision`.
  Downloads report through `&mut dyn FnMut(Event)`: forward to the event emitter.
- yt-dlp/deno presence for doctor: check the managed tools dir `Cache::tools()` and PATH; do not download.
## Files to touch
- `crates/riff-stem/src/{models_cmd.rs, doctor_cmd.rs, lib.rs}`, `crates/riff-stem/tests/cli.rs`
- `docs/decisions.md` (one line: doctor has no free-disk figure, D12)
## Steps
1. `models list`: every registry entry, per-precision `downloaded` from the temp/real cache.
2. `models pull <id|preset> [--precision]` per D11; unknown id = exit 2; download failure = exit 3.
3. `models rm <id|preset>`; nothing to remove is ok (`removed: 0`).
4. `doctor`: probe + cache root/size + tools presence. Never fails because there is no GPU (exit 0, reason shown).
## Acceptance
- `bash scripts/check.sh` passes.
- Tests with a temp `RIFF_STEM_CACHE`: `models list --json` lists `mel-roformer-vocals` with `downloaded: false`;
  after placing a fake file at the model path, `downloaded: true`, and `models rm` removes it; `models pull nope`
  exits 2 with a JSON error; `doctor --json` exits 0 and has `auto`, `gpu` and `downloads`.
## Out of scope
Real model downloads (URLs go live in L5).
