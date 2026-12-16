---
tier: economy
why: run existing ignored download tests and one CLI command against live URLs
depends: [07]
---
# 09 Verify live Hugging Face downloads (owner upload first)
## Goal
Every registry URL resolves on Hugging Face and a fresh cache downloads and verifies each model.
## Context
- Owner gate: `curl -sIL -o /dev/null -w "%{http_code}" <url>` for each registry `url` returns 200. If any is not
  200: status `blocked: needs owner (hf upload, loop.md Owner actions)` and stop.
- Ignored real-download tests exist in `crates/riff-stem-runtime` (D9 in `docs/loops/02-runtime/loop.md`: "real-
  download tests stay ignored until then"); find them with `grep -rn "#\[ignore" crates/riff-stem-runtime`.
## Files to touch
- `docs/models.md` (status line), test files only if a test hard-codes the old "not live" assumption
## Steps
1. Run the runtime's ignored download tests with a temp `RIFF_STEM_CACHE`.
2. For each registry id: `RIFF_STEM_CACHE=$(mktemp -d) cargo run -q --release -p riff-stem -- models pull <id> --json`
   for each precision; expect `status: ok`. Delete the temp caches.
3. Note "published, verified YYYY-MM-DD" in `docs/models.md`.
## Acceptance
- Step 1 and 2 pass; `bash scripts/check.sh` passes.
## Out of scope
Re-uploading.
