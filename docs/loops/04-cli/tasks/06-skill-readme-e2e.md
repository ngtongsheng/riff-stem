---
tier: standard
why: docs from a fixed contract plus one scripted GPU run
depends: [02, 05]
---
# 06 Skill file, README, real CUDA run
## Goal
Agents have `skills/riff-stem/SKILL.md` and a README "For agents" section; the real binary separates the eval clip
on CUDA and reruns cached.
## Context
- Decisions D14, D15, D16 in `docs/loops/04-cli/loop.md`. Contract: `cargo run -q -p riff-stem -- describe`.
- Model files: `$RIFF_STEM_SCRATCH/cache/models` (main checkout scratch, L2 D1); registry sha256 in `registry/models.toml`.
- GPU commands: `bash scripts/gpu.sh --restore` first, then `bash scripts/gpu.sh <cmd>`; long runs in the background
  with output in `scratch/logs/`.
## Files to touch
- `skills/riff-stem/SKILL.md`, `README.md`, `crates/riff-stem/tests/real_model.rs`
## Steps
1. Write SKILL.md per D14 (use the `writing-for-agents` skill if installed). Every command and flag in it must exist in `--help`.
2. README: replace "Not usable yet" with the current state (v0.1 in progress, models published in L5), add "For agents".
3. `real_model.rs` (`#[ignore]`): seed a temp cache per D15, run the binary with `--json` on `scratch/eval/mix.wav`,
   assert `status: "ok"`, CUDA device in the result or a `fallback` event absent, stems exist; rerun, assert `cached: true`.
4. Run it: `bash scripts/gpu.sh cargo test -p riff-stem --release --test real_model -- --ignored --nocapture`.
   Record wall time and device in `docs/decisions.md`.
## Acceptance
- `bash scripts/check.sh` passes.
- The ignored real-model test passes on the RTX desktop through `gpu.sh`; the AI stack comes back (`health-check.bat` ok).
## Out of scope
Release packaging, installers (L6). Publishing models (L5).
