---
tier: standard
why: normal library work against well-documented crates with clear round-trip tests
depends: []
---
# 04 core audio I/O: decode, resample, WAV/FLAC
## Goal
New crate `crates/riff-stem-core` with an audio module: decode a path or an in-memory buffer to planar stereo f32
at 44.1 kHz, ffmpeg fallback, and write WAV (f32) and FLAC (24-bit) atomically.
## Context
- Decisions P18, D2, D3, D4, D5, D11 in `docs/loops/03-core/loop.md`. Workspace conventions: copy
  `crates/riff-stem-dsp/Cargo.toml` (workspace package fields, `[lints] workspace = true`, `publish = false`).
- Read the resolved versions' docs (`cargo doc` or the crate source in `~/.cargo/registry`) for symphonia, rubato,
  hound, flacenc before coding.
- ffmpeg fallback only when symphonia cannot probe/decode (unsupported format or codec) and `ffmpeg` is on PATH:
  `ffmpeg -v error -i pipe:0 -f f32le -ac 2 -ar 44100 pipe:1` fed from the buffer (or `-i <path>`). No ffmpeg: Input
  error naming the format and saying ffmpeg on PATH would handle it. Tests needing ffmpeg skip with a note when absent.
- Fixtures in `fixtures/golden/core/` (< 300 KB total), made once with ffmpeg on the desktop and committed with the
  command lines in a `README.md` there: 1 s stereo 48 kHz test tone as 16-bit WAV, FLAC, MP3, Ogg Vorbis, AAC in
  M4A, Opus (ffmpeg path), and a mono 22.05 kHz WAV. Lossy formats: check length within codec padding and energy at
  the tone frequency, not samples.
- FLAC: if `flacenc` (or another pure-Rust encoder) cannot pass an exact round trip (encode 24-bit, decode with
  symphonia, equal to the quantised input), drop FLAC: add a `docs/backlog.md` item, log a `decision`, and make
  `Format::Flac` absent.
## Files to touch
- `crates/riff-stem-core/Cargo.toml`, `src/lib.rs`, `src/audio/{decode,resample,write}.rs` (or similar focused files)
- `fixtures/golden/core/` (fixtures + README)
- `docs/decisions.md` (channel rule, output formats)
## Steps
1. Crate skeleton with error type (`thiserror`, `kind()` per D11).
2. Decode (path, bytes), channel mapping (D3), resample (rubato, high-quality sinc), ffmpeg fallback.
3. Writers with `.part` + rename (D5).
## Acceptance
- `cargo test -p riff-stem-core` passes: per-format decode tests; 48 kHz 1 kHz sine resampled to 44.1 kHz vs the
  analytic sine >= 60 dB SNR away from the edges; mono duplicated; WAV round trip exact; FLAC round trip exact (or
  the logged backlog path); a failed write leaves no `.part` or final file.
- `bash scripts/check.sh` passes.
## Out of scope
Separation, stdin/URL handling (L4 passes bytes), sidecars, MP3 output.
