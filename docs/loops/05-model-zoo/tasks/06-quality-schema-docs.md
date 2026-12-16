---
tier: standard
why: small schema change with validation and tests, plus doc text
depends: [05]
---
# 06 Registry quality table + preset docs
## Goal
The manifest accepts `[model.quality]` (D7) and rejects `quality-evaluated` without it; README, SKILL.md and CLI
help name the presets that actually shipped.
## Context
- D7, D4. `crates/riff-stem-runtime/src/registry.rs` (`RawEntry` with `deny_unknown_fields`, `TryFrom`, tests at
  the bottom). `README.md:9` ("One preset exists today: `best`"), `skills/riff-stem/SKILL.md:25`,
  `crates/riff-stem/src/cli.rs:44` (`/// Preset (\`best\`) or model id.`). The `--help` text may be in the contract
  schema fixture; if `describe` output changes, update `crates/riff-stem/tests/fixtures/contract.schema.json`
  per L4 D3.
## Files to touch
- `crates/riff-stem-runtime/src/registry.rs`, `README.md`, `skills/riff-stem/SKILL.md`, `crates/riff-stem/src/cli.rs`
## Steps
1. `Quality { dataset, metric, precision, vocals_db: Option<f64>, instrumental_db: Option<f64> }`, optional on the
   entry; validation: status `quality-evaluated` needs it. Tests: parses with and without; rejects the bad combo.
2. Docs: list shipped presets from `registry/models.toml` with one line each (karaoke stems per D4; id-only models
   via `--preset <id>`); point to `docs/models.md` for licences.
## Acceptance
- `bash scripts/check.sh` passes, including the new registry tests.
## Out of scope
Filling SDR numbers (#08). Contract changes.
