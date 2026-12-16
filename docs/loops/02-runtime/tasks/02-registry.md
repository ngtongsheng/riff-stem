---
tier: standard
why: manifest parsing and file bookkeeping with clear rules; tests cover it
depends: [01]
---
# 02 Model registry + model cache
## Goal
Embedded `registry/models.toml` parsed into typed entries, and `models::{list, pull, rm, path}` on a `Cache`:
list shows each model's status level and whether each precision file is downloaded; pull uses task 01's download.
## Context
- Decisions P5, P16, D9 in `docs/loops/02-runtime/loop.md`. Values for the seed entry: `docs/spike.md` (model and
  ONNX export sections: file names, sizes, sha256, n_fft 2048, hop 441, dim_t 1101, num_overlap 1, IO
  `[batch, 2050, 1101, 2]`, licence evidence). VRAM per chunk: fp32 12547 MiB, fp16 6435 MiB (spike table).
- Fields per model: id, arch, preset, stems, chunk params, licence, source, status, and per precision: file, url,
  size, sha256, vram_per_chunk_mib. `include_str!` the manifest; a unit test parses it (a broken manifest fails CI).
- Model lookup by id and by preset. Unknown id = error kind `Input`.
## Files to touch
- `registry/models.toml`
- `crates/riff-stem-runtime/src/registry.rs`, `src/models.rs`, `src/lib.rs`, `Cargo.toml`
- `crates/riff-stem-runtime/tests/models.rs`
## Steps
1. Write the manifest with the D9 seed entry.
2. Typed parse (`serde` + `toml`), status enum with the four P16 levels.
3. `list`, `pull(id, precision, events)`, `rm(id)`, `path(id, precision) -> Option<PathBuf>`; tests with a test manifest
   string and the local test server from task 01 (reuse its helper; move it to `tests/common/mod.rs` if needed).
## Acceptance
- `cargo test -p riff-stem-runtime` passes.
- `bash scripts/check.sh` passes.
## Out of scope
- More models (L5), CLI output format (L4), checking the HF URL is live (uploaded in L5).
