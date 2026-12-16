---
tier: standard
why: schema change with clear rules plus a small error classifier; touches two existing crates lightly
depends: [02]
---
# 05 Registry per-arch params + engine OOM error
## Goal
The registry describes MDX-Net chunk params next to Roformer's (D7), and the engine reports out-of-memory as its own
error (D8), re-exported by the runtime.
## Context
- Decisions D7, D8 in `docs/loops/03-core/loop.md`. MDX fields: `fixtures/golden/mdx/params.json` (#02).
- `crates/riff-stem-runtime/src/registry.rs` (`ChunkParams`, `deny_unknown_fields`, embedded-manifest test),
  `registry/models.toml` (must parse unchanged). Callers of `ChunkParams` in runtime (grep) adapt.
- ORT OOM text: CUDA EP / BFC arena messages contain "Failed to allocate memory" or "out of memory"
  (case-insensitive); CPU allocation failures similar. Classify in one pure function in the engine with unit tests;
  #07 confirms the strings on a real failure and adjusts.
## Files to touch
- `crates/riff-stem-runtime/src/registry.rs`, `src/lib.rs` (re-export engine `Error` as `EngineError`)
- `crates/riff-stem-engine/src/error.rs`, `src/session.rs`
- `docs/decisions.md` (the MDX schema, so L5 can add the Voc_FT entry)
## Steps
1. Per-arch chunk params; parse tests: Roformer entry unchanged, valid MDX test manifest, MDX fields on a Roformer
   arch rejected, unknown arch rejected.
2. `Error::OutOfMemory { message }` from `Engine::run` (and load) when the classifier matches; unit tests.
## Acceptance
- `cargo test -p riff-stem-runtime -p riff-stem-engine` passes; `bash scripts/check.sh` passes.
## Out of scope
Shipping an MDX registry entry (L5), retry logic (core #06).
