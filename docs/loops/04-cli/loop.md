# Loop 04: Agent CLI
Program: 01-v0-1
Orchestrator: standard
## Goal
New crate `crates/riff-stem` builds the `riff-stem` binary on top of `riff-stem-core` and `riff-stem-runtime`:
`separate` (files, globs, URLs, stdin; batch with one loaded model), `models list|pull|rm`, `doctor`, `describe`,
`cache dir|clear`, with the P12 agent contract (one JSON object on stdout, NDJSON events on stderr, exit codes,
`schema_version`, JSON Schema from `describe`), P14 idempotent outputs and P32 batch results. Plus the agent skill
`skills/riff-stem/SKILL.md` and a README agent section. Done = `bash scripts/check.sh` passes and, on the Windows
RTX desktop, `riff-stem separate` on the eval clip runs on CUDA through `gpu.sh`, then reruns as `cached: true`.

## Decisions
| ID | Decision | Why | Rejected |
|---|---|---|---|
| P2 | Layers dsp, engine, runtime, core, cli; the CLI calls core (and runtime for models, cache, doctor, yt-dlp) | see program | |
| P6 | Default preset `best` on every device; progress events carry an ETA | see program | |
| P12 | stdout = one JSON object per run (not a TTY, or `--json`) with `schema_version`; NDJSON events `queued`, `download`, `progress`, `fallback`, `done` on stderr; human text on a TTY. Exits 0 ok, 2 bad input/flags, 3 download, 4 forced device, 5 OOM, 6 source; `describe` prints the JSON Schema; contract semver is independent of the crate | see program | MCP server (backlog) |
| P13 | `separate <inputs...>` (`--preset`, `--stems`, `--out`, `--format wav\|flac`, `--device`, `--precision`, `--force`, plus `--max-memory` from P15 and `--yt-dlp` from P19), `models list\|pull\|rm`, `doctor`, `describe`, `cache dir\|clear`; batch reuses one loaded model | see program | |
| P14 | Skip when the output stems exist and the sidecar key (input content hash + model id + options) matches; `"cached": true`; `--force` reruns; outputs `<out>/<base>.<stem>.<ext>` | see program | |
| P19 | URL inputs go through runtime `YtDlp` (managed, `--yt-dlp` override); JSON adds `source.url`, `source.title`, `source.duration`; outputs named from the title | see program | |
| P27 | Cargo feature `managed-tools` (default on) passes through to runtime; off = yt-dlp from PATH or `--yt-dlp` | see program | |
| P30 | No test touches the real cache dir, prompts or needs a token; network tests are `#[ignore]` | see program | |
| P32 | Top-level `status` `ok\|partial\|failed` + per-input `results` (own status, stems or error code); exit 0 all ok, 7 partial, else the first failure's code | see program | |
| P33 | `--device` values: `auto`, `cuda`, `coreml`, `cpu`. No `directml` in v0.1 | see program | |
| D1 | Crate `crates/riff-stem` (package and bin `riff-stem`), lib + thin `main.rs`. The lib exposes `run(args, io, backend) -> exit code`; `io` carries stdout, stderr and their TTY flags; `backend` is a small trait (load a separator, open a URL source) whose real impl calls core/runtime and whose test impl uses `Separator::with_network` with a fake network and a fake source. No other seam | default; separation, batch and URL paths testable in process without ORT, GPU or network | env-var test hooks in the binary, `assert_cmd` |
| D2 | New crates (read the resolved version's docs first): `clap` 4 (derive), `serde` + `serde_json`, `schemars` 1.x, `glob`, `sha2` (runtime already uses it), `anyhow` (only for unexpected errors, P24); dev `tempfile`. No `ctrlc`, `indicatif`, `assert_cmd`, `sysinfo`. Anything else needs a `decision` log line | default; each is the mature choice for its job | |
| D3 | One `contract` module holds every stdout object and event as serde + `JsonSchema` types; nothing else builds JSON by hand. `describe` prints the generated JSON Schema (draft 2020-12) of all command results and events plus the exit-code table. `SCHEMA_VERSION = "1.0.0"`. The schema is committed at `crates/riff-stem/tests/fixtures/contract.schema.json`; a test fails when `describe` differs, so a contract change is a deliberate fixture update plus a semver bump | default; schema derived from the types, never duplicated | hand-written schema |
| D4 | Modes: stdout JSON when stdout is not a TTY or `--json` (global flag); stderr NDJSON when stderr is not a TTY or `--json`; otherwise human text and a single `\r` progress line. Flag errors in JSON mode still print one JSON object (`status: "failed"`, `error {code, kind, message}`) and exit 2; `--help`/`--version` stay clap text | default; agents never see prose on stdout | |
| D5 | Exit codes beyond P12/P32: 1 = unexpected internal error, 8 = output write failed (core `Output`), 130 = cancelled (core `Cancelled`; no signal handler in v0.1, Ctrl-C kills the process and `.part` files keep outputs whole) | default; P12 has no code for these (L2 D11) | reuse 2 for write failures |
| D6 | Events: one JSON object per line `{"event": ..., ...}`. `download {what, done, total}`, `queued {position}`, `fallback {from, to, reason}` map runtime `Event` 1:1; `progress {input, fraction, eta_seconds}` from core's progress callback, emitted when the fraction rises >= 0.01 or reaches 1.0, ETA from elapsed/fraction on every device; `done {input, status}` per input. `input` = index into `results` | default; throttled so agents' logs stay small | per-chunk events |
| D7 | Inputs: `-` = stdin (once at most, base name `stdin`); `http://`/`https://` = URL; an argument with `*?[` that is not an existing path = glob (`glob` crate; no match = an Input failure for that entry); otherwise a file. Order kept, duplicates dropped. `--out` defaults to the current directory | default; Windows shells do not expand globs | input's parent dir as default out |
| D8 | Batch: the model loads lazily on the first input that is not cached, once. A load failure fails that input and every later uncached input with the same code (no reload per input). Per-input Input, Source and Output failures do not stop the batch | default; all-cached batches never touch the GPU | |
| D9 | Sidecar `<out>/<base>.riff-stem.json` written last (via `.part` + rename) with key = sha256 of the input bytes, model id, requested precision (`auto` or the value), stems filter, format, crate version, plus the stem file names. Hit = every listed stem exists and the key matches; requested `auto` matches any recorded precision. URLs hash the fetched audio bytes, so a URL hit still downloads but skips separation | default; content hash survives renames; device left out of the key | key on path + mtime, URL-only key |
| D10 | URL base name = yt-dlp title sanitised: `<>:"/\|?*` and control chars to `_`, trimmed of spaces and dots, max 150 chars, Windows reserved names (`CON`, `NUL`, ...) get a `_` suffix, empty = `source`. Two inputs with the same base name in one batch: the later gets ` (2)`, ` (3)` | default; one rule on every OS | |
| D11 | `models pull <id\|preset> [--precision]`: no flag = the precision `auto` would use on this machine (from `runtime::probe`); `models list` shows every registry entry with id, preset, arch, stems, licence, source, status and per-precision `{file, size, downloaded}`; `rm` removes all of a model's files | default; avoids pulling 1.4 GB the device never uses | pull every precision |
| D12 | `doctor` = `runtime::probe` (GPU/driver facts or the reason none, what `auto` uses, downloads still needed with sizes) + cache root and its size on disk + yt-dlp/deno presence. Free disk space is left out (std has no API; `sysinfo` rejected in L3) and logged in `docs/decisions.md` | default; narrower than P13's "disk" | new dep |
| D13 | `cache clear` deletes the cache root's contents with no prompt and reports bytes freed; a file in use (another run holds it) is a failure listing that path, exit 1. `cache dir` prints the root | default; agents cannot answer prompts | confirmation prompt |
| D14 | Skill file `skills/riff-stem/SKILL.md`: frontmatter `name`, `description`; body = when to use, the commands, how to read stdout JSON and NDJSON, exit codes, idempotency and retry advice, and "run `riff-stem describe` for the schema". README gets an "For agents" section linking it. Follow the `writing-for-agents` skill if installed | default; P12/P13 surface | |
| D15 | Real-model check (#06): an `#[ignore]` test (and the commands in its doc comment) seeds a temp `RIFF_STEM_CACHE` with the main checkout's model files whose sha256 matches the registry (from `$RIFF_STEM_SCRATCH/cache/models`, else `scratch/models`), then runs the built binary on `scratch/eval/mix.wav` through `bash scripts/gpu.sh`. The Hugging Face URLs are not live until L5 | default; L2 D1 shared scratch | wait for L5 |
| D16 | Every task that runs a GPU command starts with `bash scripts/gpu.sh --restore` (L1 D10); executors prepend `~/.cargo/bin` to PATH and set `RIFF_STEM_SCRATCH=C:/Users/PC/projects/riff-stem/scratch` (L2 D1) | default; carried from L1/L2 | |
| Preflight | none new: pushes go to `dev` (allow rule), no secrets, no installer, no sign-in. Network-dependent tests stay ignored | program preflight covers it | |

## Tasks
| # | Task | Status | Depends | Tier |
|---|---|---|---|---|
| 01 | CLI crate, agent contract, `describe`, `cache` | done | | frontier |
| 02 | `models list\|pull\|rm` + `doctor` | done | 01 | standard |
| 03 | `separate`: files, globs, stdin, batch, events | done | 01 | standard |
| 04 | Idempotent outputs (sidecar, `--force`) | done | 03 | standard |
| 05 | URL inputs via yt-dlp | done | 04 | standard |
| 06 | Skill file, README, real CUDA run | done | 02, 05 | standard |
<!-- status: todo | in-progress | done | blocked: <reason> -->

## Owner actions
None. (Optional, not gating: on omarchy, `cargo run -p riff-stem -- doctor --json` to see the Linux CUDA probe.)

## Log
<!-- one line per event: YYYY-MM-DD · #NN · result · next -->
2026-12-16 · #01 · started · tier frontier
2026-12-16 · #01 · decision · core depends on runtime with default-features = false so the CLI managed-tools switch works (P27)
2026-12-16 · #01 · decision · stdout objects carry a command field; error kinds in_use and internal exit 1
2026-12-16 · #01 · done, checks pass
2026-12-16 · #01 · usage stale · 8 min · tier frontier · runner claude-subagent
2026-12-16 · #02 · started · tier standard
2026-12-16 · #02 · decision · schema stays 1.0.0 (D3): contract is unreleased, subagent bump to 2.0.0 reverted
2026-12-16 · #02 · decision · rm disk errors map to in_use (exit 1); model status emitted snake_case
2026-12-16 · #02 · done, checks pass
2026-12-16 · #02 · usage stale · 3 min · tier standard · runner claude-subagent
2026-12-16 · #03 · started · tier standard
2026-12-16 · #03 · decision · base-name collisions compare case-insensitively; input decoded before lazy model load
2026-12-16 · #03 · done, checks pass
2026-12-16 · #03 · usage stale · 3 min · tier standard · runner claude-subagent
2026-12-16 · #04 · started · tier standard
2026-12-16 · #04 · decision · existing sidecar deleted before stems are overwritten, so a half-failed run cannot leave a false hit
2026-12-16 · #04 · done, checks pass
2026-12-16 · #04 · usage stale · 2 min · tier standard · runner claude-subagent
2026-12-16 · #05 · started · tier standard
2026-12-16 · #05 · decision · base names also capped at 200 bytes (255-byte filename limit)
2026-12-16 · #05 · decision · yt-dlp resolve failure remembered for the run, keeps runtime error kind (tool download = exit 3)
2026-12-16 · #05 · done, checks pass
2026-12-16 · #05 · usage stale · 6 min · tier standard · runner claude-subagent
2026-12-16 · #06 · started · tier standard
2026-12-16 · #06 · decision · added Separator::placement() so results report device and precision (needed to prove the CUDA run)
2026-12-16 · #06 · decision · --preset help lists only best; fast does not resolve in the registry
2026-12-16 · #06 · decision · orchestrator rerun on RTX: cuda fp16 7.34 s, cached rerun 0.02 s, AI stack healthy
2026-12-16 · #06 · done, checks pass
2026-12-16 · #06 · usage stale · 5 min · tier standard · runner claude-subagent
2026-12-16 · vault · C:/Users/PC/vault/sessions/riff-stem/2026-12-16-loop-04-cli.md
2026-12-16 · merged to dev
