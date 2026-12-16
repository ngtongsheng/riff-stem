---
tier: standard
why: main command, but every piece (core API, contract, seam) exists; batch and event rules are spelled out
depends: [01]
---
# 03 `separate`: files, globs, stdin, batch, events
## Goal
`riff-stem separate <inputs...>` separates files, globs and `-` with one lazily loaded model, emits progress
events and prints the P32 batch result with the right exit code.
## Context
- Decisions P6, P12, P13, P32, D1, D5-D8, D10 (duplicate base names) in `docs/loops/04-cli/loop.md`.
- Core: `Separator::load(options, events)`, `separate_file`, `separate_pcm`, `write_stems(stems, out, base, format)`,
  `Options {model, device, precision, max_memory_mib, stems, format, cache}`, `audio::load_bytes` for stdin
  (`crates/riff-stem-core/src/{separator.rs, audio/mod.rs}`). `--preset` takes a preset name or a model id.
- Seam: `Backend` from #01; tests use `Separator::with_network` + a fake network (copy the pattern in
  `crates/riff-stem-core/tests/separate.rs`) and tiny synthetic WAVs written with `hound` in a temp dir.
## Files to touch
- `crates/riff-stem/src/{separate_cmd.rs, inputs.rs, progress.rs, lib.rs}`, `crates/riff-stem/tests/separate.rs`
## Steps
1. `inputs.rs`: D7 expansion (stdin, URL detection kept as a variant for #05 that returns "not supported yet", glob, file), dedupe, base names + D10 collision suffixes. Unit tests.
2. `progress.rs`: D6 throttle + ETA; pure, unit tested with a fake clock.
3. `separate_cmd.rs`: lazy load on first input (D8), per-input result, events, P32 exit.
## Acceptance
- `bash scripts/check.sh` passes.
- In-process tests via the seam: two files give two ok results with stem paths that exist and exit 0; one missing
  file plus one good file gives `status: "partial"` and exit 7; stdin bytes give `stdin.vocals.wav`; a load failure
  marks every input failed with its code; `--stems vocals` writes only vocals; NDJSON lines parse and `progress`
  fractions are monotonic ending at 1.0; a glob with no match is an Input failure.
## Out of scope
Sidecar/caching (#04), URLs (#05).
