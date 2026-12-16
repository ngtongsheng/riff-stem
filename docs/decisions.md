# Decisions

Behaviour decisions made during loops. Plan-level decisions live in `docs/programs/`.

- 2026-12-16 · L1 #06 · CUDA EP uses `arena_extend_strategy = kSameAsRequested`, hard-coded in `riff-stem-engine`. The default power-of-two growth took 14.7 GB on a 16 GB card and the Windows driver paged VRAM (warm 16.4 s vs 6.6 s).
- 2026-12-16 · L1 #06 · fp16 is the GPU default (P7): SDR change vs fp32 is -0.008 dB vocals and +0.003 dB instrumental. fp32 stays the parity and golden reference.
- 2026-12-16 · L1 #06 · Input shorter than one chunk is zero-padded to a full chunk and the output trimmed: the fixed-shape graph (D5) cannot take audio-separator's short chunk.
