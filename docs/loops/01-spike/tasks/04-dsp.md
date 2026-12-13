---
tier: frontier
why: numeric parity with torch.stft/istft and audio-separator's chunk/overlap-add to 40 dB is subtle (padding, windows, normalisation, edges)
depends: [02]
---
# 04 stemsplit-dsp: STFT, iSTFT, Roformer chunking
## Goal
`stemsplit-dsp` provides STFT/iSTFT and the Roformer chunk + overlap-add scheme in pure Rust, matching the
committed goldens: SNR >= 60 dB for STFT round trips and >= 40 dB for the full chunk scheme.
## Context
- Decisions D5, D6, D8, P24. Goldens and their parameter JSON in `fixtures/golden/dsp/` (task 02).
- Port chunking from the installed `mdxc_separator.py` (tools/reference venv): read the demix loop for chunk size,
  step, fade/window, padding at start and end, and how outputs are summed and normalised.
- Use `realfft` for the FFT and `ndarray-npy` (or a small reader) to load `.npy` in tests only (dev-dependency).
  Read the resolved versions' docs first.
- Keep the API PCM-buffer based and allocation-aware: the network call is a closure
  `FnMut(&SpecChunk) -> Result<SpecChunk>` so engine and tests plug in.
## Files to touch
- `crates/stemsplit-dsp/Cargo.toml`, `src/lib.rs`, `src/stft.rs`, `src/chunk.rs`, `src/error.rs`
- `crates/stemsplit-dsp/tests/golden.rs`
## Steps
1. `Stft::new(n_fft, hop, window)` with forward (centre + reflect pad like torch) and inverse; complex layout the
   ONNX graph expects (task 03 records it in `docs/spike.md`; until then follow the golden JSON).
2. `Chunker` that splits a stereo buffer into chunks, calls the network closure per batch of chunks, and
   overlap-adds results exactly like the reference.
3. Golden tests: STFT forward vs golden, round trip, full scheme with identity network vs golden.
4. Unit tests for edge cases: input shorter than one chunk, exact multiple of the step, mono rejected with an error.
## Acceptance
- `cargo test -p stemsplit-dsp` passes; golden tests print their SNR (STFT >= 60 dB, chunk scheme >= 40 dB).
- `bash scripts/check.sh` passes.
## Out of scope
- MDX-Net chunking (L2), resampling, file I/O, ort.
