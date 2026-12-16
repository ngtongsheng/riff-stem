---
tier: frontier
why: sets the public agent contract (types, schema, modes, exit codes) and the test seam every later task builds on
depends: []
---
# 01 CLI crate, agent contract, `describe`, `cache`
## Goal
`crates/riff-stem` exists with every P13 command parsed (unimplemented commands return a clear internal error for
now), the contract module, output modes, exit-code mapping, the `Backend` seam, and working `describe`,
`cache dir` and `cache clear`.
## Context
- Decisions P12, P13, P27, P30, P32, P33, D1-D6, D13 in `docs/loops/04-cli/loop.md`. Read them first.
- Error kinds to map: `riff_stem_core::ErrorKind` (Input 2, Download 3, DeviceForced 4, Source 6, OutOfMemory 5,
  Cancelled 130, Output 8) in `crates/riff-stem-core/src/error.rs`; runtime errors via `riff_stem_runtime::ErrorKind`.
- Runtime `Event` (`crates/riff-stem-runtime/src/event.rs`) maps 1:1 to NDJSON `download`, `queued`, `fallback`.
- Cache: `riff_stem_runtime::Cache::from_env()` (`RIFF_STEM_CACHE` override), `Cache::root()`.
- Separator seam: `riff_stem_core::Separator::{load, with_network}`, `Network` trait (see
  `crates/riff-stem-core/tests/separate.rs` for a fake network).
- Workspace lints: edition 2024, `unsafe_code = "forbid"`, clippy `-D warnings`. `[lints] workspace = true`.
## Files to touch
- `crates/riff-stem/Cargo.toml` (features: `default = ["managed-tools"]`, `managed-tools = ["riff-stem-runtime/managed-tools"]`; runtime dep with `default-features = false`)
- `crates/riff-stem/src/{main.rs, lib.rs, cli.rs, contract.rs, output.rs, exit.rs, backend.rs, cache_cmd.rs}` (split as fits; one responsibility per file)
- `crates/riff-stem/tests/{cli.rs, fixtures/contract.schema.json}`
## Steps
1. Read the resolved docs of `clap`, `schemars` 1.x and `serde_json` (`~/.cargo/registry/src/*/<crate>-<ver>/`) before writing code.
2. clap derive: global `--json`; subcommands and flags exactly as P13/P33/D7; parse with `try_parse_from` so D4's JSON flag errors work.
3. `contract.rs`: result types per command (`separate` with top-level `status` + `results[]` per P32, each result
   `{input, status, cached, model, device, precision, stems: [{name, path}], source?, error?: {code, kind, message}}`; `models`, `doctor`,
   `cache`, `describe`) and the event enum, all `Serialize + JsonSchema`, each stdout object with `schema_version`.
   Leave fields later tasks fill (sidecar, source) in the types now so the schema is set once.
4. `output.rs`: the D4 mode switch; `emit_event` (NDJSON or human) and `finish` (one stdout object or human text).
5. `exit.rs`: kind to code (D5, P32 batch rule as a pure fn over per-input codes).
6. `backend.rs`: `Backend` trait (load separator with options + event sink; resolve/open a URL source) + `RealBackend`.
7. `describe` prints the schema + exit-code table; write the fixture from it and a test that compares.
8. `cache dir` / `cache clear` per D13.
## Acceptance
- `bash scripts/check.sh` passes.
- Tests (process level via `env!("CARGO_BIN_EXE_riff-stem")`, temp `RIFF_STEM_CACHE`): `describe` equals the
  fixture and parses as JSON; `--json separate` with no inputs or a bad `--device` prints one JSON object with
  `status: "failed"` and exits 2; `cache dir --json` prints the temp root; `cache clear --json` empties it and
  reports bytes. Unit tests: batch exit rule (all ok 0, mixed 7, all failed = first code).
## Out of scope
Implementing `separate`, `models`, `doctor` (later tasks). Signal handling.
