---
tier: frontier
why: refactors the golden-proven chunker into stages and ports a second scheme; both must stay bit-faithful
depends: [02]
---
# 03 dsp: staged chunk API + MDX scheme
## Goal
`riff-stem-dsp` exposes chunking as separate stages (plan, analyse a batch, synthesise a batch, finish) for both
the Roformer and the MDX-Net scheme, so core can run STFT, model and iSTFT on different threads (P15). The
sequential `Chunker::run` stays as a thin composition and every existing golden still passes.
## Context
- Decisions D6, P15 in `docs/loops/03-core/loop.md`. Current code: `crates/riff-stem-dsp/src/{chunk,stft}.rs`,
  goldens `crates/riff-stem-dsp/tests/golden.rs` (bar >= 90 dB). MDX facts: `fixtures/golden/mdx/params.json` and
  the `docs/spike.md` MDX section (#02).
- Core will drive both schemes through one pipeline: give them a common shape (trait or enum; your call, smallest
  that works). Analysis and synthesis must be usable from different threads (Send state, or analysis needs only
  `&self` plus its own `Stft`), with the network call in between on the caller's thread.
- The batch tensor must carry its 4-D shape: Roformer `[b, rows, frames, 2]`, MDX per params.json. Generalise
  `SpecChunk` or add a type; keep the Roformer layout unchanged.
- Short input: core pads (D6), so dsp may require at least one chunk; keep current behaviour or document the change.
## Files to touch
- `crates/riff-stem-dsp/src/chunk.rs`, `src/mdx.rs` (new), `src/lib.rs`, `src/stft.rs` if needed
- `crates/riff-stem-dsp/tests/golden.rs` (MDX sets)
## Steps
1. Split Roformer chunking into stages; `Chunker::run` composes them; unit tests show staged == run bit-for-bit
   for batch 1 and 3.
2. Port the MDX scheme from params.json and audio-separator's source; MDX golden tests (committed set, plus the
   `$RIFF_STEM_SCRATCH/golden/mdx` set when present, else skip with a note).
## Acceptance
- `cargo test -p riff-stem-dsp` passes: all Roformer goldens and the MDX goldens >= 90 dB.
- `bash scripts/check.sh` passes.
## Out of scope
Threads (core #06), I/O, engine.
