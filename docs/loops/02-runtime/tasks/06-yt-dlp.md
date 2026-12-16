---
tier: standard
why: signature verification and process handling need care, but the design is fixed in P19/D11
depends: [01]
---
# 06 Managed yt-dlp + deno
## Goal
`source::YtDlp` resolves the yt-dlp binary (`--yt-dlp` override path > managed cache copy > PATH when `managed-tools`
is off), ensures deno beside it, and `open(url) -> (SourceMeta { url, title, duration }, impl Read)` streaming best
audio from yt-dlp's stdout. A 403/extraction failure updates yt-dlp once (verified) and retries once, then error
kind `Source`.
## Context
- Decisions P19, P27, D2, D11, D13 in `docs/loops/02-runtime/loop.md`. riff-stem contains no download code for
  media: only yt-dlp does that.
- yt-dlp release assets: `yt-dlp.exe`, `yt-dlp_linux`, `yt-dlp_macos`, `SHA2-256SUMS`, `SHA2-256SUMS.sig`
  (https://github.com/yt-dlp/yt-dlp/releases/latest). Public key: `public.key` in the yt-dlp repo; embed it with
  `include_str!` from `crates/riff-stem-runtime/keys/yt-dlp.asc`, record its fingerprint in `docs/decisions.md`.
  Verify the detached signature with `pgp` (read its docs for the resolved version), then the asset hash.
- deno: pin the latest stable release at execution time; assets `deno-x86_64-pc-windows-msvc.zip`,
  `deno-x86_64-unknown-linux-gnu.zip`, `deno-aarch64-apple-darwin.zip` and their `.sha256sum`. Check yt-dlp's docs
  for how it finds deno (PATH or `--js-runtimes deno:<path>`); prefer the explicit flag.
- Metadata first (`-J`/`--print`, where extraction errors show) with the retry policy; then stream with `-f bestaudio
  -o -`. Unix: set the executable bit after download.
- Unit-test with a fake yt-dlp: a small script or a test binary that prints canned JSON / fails with "HTTP Error 403"
  the first time; a signature test with a throwaway key generated in the test (pgp crate), never the network.
## Files to touch
- `crates/riff-stem-runtime/src/source.rs`, `src/tools.rs` (managed binaries), `src/lib.rs`, `Cargo.toml` (feature `managed-tools`)
- `crates/riff-stem-runtime/keys/yt-dlp.asc`
- `crates/riff-stem-runtime/tests/source.rs`
- `docs/decisions.md`
## Steps
1. Verified fetch of yt-dlp (sig + hash) and deno (pinned hash) into `tools/` via task 01's download.
2. `YtDlp::open` with metadata + retry policy and the stream.
3. Tests per Context; an ignored network test fetches both tools into a temp cache and reads metadata of one
   short Creative Commons video (pick one, URL in the test).
## Acceptance
- `cargo test -p riff-stem-runtime source` passes offline.
- `cargo test -p riff-stem-runtime --no-default-features` builds and tests (managed-tools off).
- `cargo test -p riff-stem-runtime -- --ignored source` passes on the Windows desktop.
- `bash scripts/check.sh` passes.
## Out of scope
- Decoding the stream (core/L2), CLI flags (L4), output naming from title (L4).
