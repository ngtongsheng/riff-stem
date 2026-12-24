# Upscale spike report: restore lossy audio with Apollo

**Verdict: no-go** under the gates as written. The ONNX file misses the error gate: 1.44e-02 against a limit of 1e-3.

All five gates had to pass, so the spike stopped there. The export itself looks correct; see [ONNX error](#onnx-error).
The spectral gate passed, but only because of where its floor sits; see [Spectral distance](#spectral-distance).

| Gate | Limit | Value | Result |
|---|---|---|---|
| High-band LSD, 20 clips | at least 20% better | `aac-128` +28.9%, `mp3-128` +40.7% | pass, both |
| ONNX max error | at most 1e-3 | 1.44e-02 (`aac-128` 1.27e-03, `mp3-128` 1.44e-02) | **fail**, both |
| CUDA speed | at least 5x realtime | not measured: stopped at the error gate | not measured |
| VRAM | at most 6144 MiB | not measured: stopped at the error gate | not measured |
| Owner blind A/B | at least 7 of 10 | not measured: stopped at the error gate | not measured |

No codec passed both measured gates. Nothing is built into the CLI or the app.

The feature under test is "restore lossy audio": the model estimates plausible treble. It does not bring back what the
encoder removed.

## Method

- Model: Apollo, code https://github.com/JusperLee/Apollo at `e84bcacc59d5455f05d86a5c97dd4aeb3c14dbb6`; weights
  `JusperLee/Apollo` on Hugging Face, revision `c68bd80fdd9c0d93d2f4a833cb154624f660a561`, `pytorch_model.bin`,
  66,541,845 bytes, SHA-256 `99d9af7f1ff20e63c393035513a655392818d66b4d7fc23d658175c1f15e8d76`.
- Clips: 20 tracks of the MUSDB18-HQ test set, 10 s each, listed [below](#clips). Tracks are shuffled with seed 15; the
  window is the 10 s with the most energy from 10 to 20 kHz. This favours songs with treble to restore.
- Lossy versions: ffmpeg at 128 kbps. `aac-128` (native AAC-LC) and `mp3-128` (libmp3lame, CBR) decide the gate.
  `opus-128` (libopus at 48 kHz, resampled back) is information only.
- Setting for every measurement: 6 s chunks, 1 s overlap, 1 s pad, batch 1, float32, TF32 off, no autocast.
- **LSD** (log-spectral distance; lower is closer to the original): Hann 2048, hop 512, bins from 10 to 20 kHz, mean over
  frames and channels. Levels under the floor count as the floor, which is 80 dB below the original's strongest bin. Gain =
  1 - mean restored / mean lossy over the 20 clips. Band and floor were fixed before the first run.
- **ONNX max error**: largest sample difference between ONNX Runtime CUDA and PyTorch CUDA, over 20 clips of each codec
  that passed LSD. The graph holds only the network; STFT and iSTFT (882/441) run outside it.
- Speed, VRAM and the blind test have a method in the loop plan and no result.

Hardware and versions: NVIDIA GeForce RTX 5060 Ti 16 GB, Windows 11, Python 3.12.11, NumPy 2.5.5. PyTorch 2.7.0+cu128 for the
reference, onnxruntime-gpu 1.32.0 for the ONNX file. ffmpeg `N-122609-g364d5dda91-20260131`.
ONNX file: `apollo.fp32.onnx`, 67,623,889 bytes, SHA-256
`e5254ac5d996b332378ce359e2f287115e21f90c31b1aafd8233a81ed1b079fc`.

Commands, from the repo root in git-bash (setup and data: [tools/upscale/README.md](../tools/upscale/README.md)):

```bash
export SSTEM_SCRATCH=C:/Users/PC/projects/sstem/scratch
run="env -u PYTHONPATH uv run --project tools/upscale python tools/upscale/"
gpu="bash C:/Users/PC/projects/sstem/scripts/gpu.sh"
${run}clips.py                            # clips.json
${run}compare_codecs.py                   # codecs.json
${run}fetch.py                            # Apollo code and weights
$gpu --restore
$gpu ${run}restore.py --device cuda       # restored/
${run}score_lsd.py                        # lsd.json
${run}export.py                           # onnx/apollo.fp32.onnx
$gpu env -u PYTHONPATH uv run --script tools/upscale/run_ort.py parity   # parity.json
```

## Spectral distance

From `lsd.json`, 10 to 20 kHz, mean of 20 clips:

| Codec | LSD lossy | LSD restored | Gain at -80 dB (the gate) | Gain at -60 dB | Gain at -100 dB | Gate |
|---|---|---|---|---|---|---|
| `aac-128` | 8.54 dB | 6.07 dB | +28.9% | +1.6% | +56.6% | pass |
| `mp3-128` | 10.12 dB | 6.00 dB | +40.7% | +9.3% | +63.8% | pass |
| `opus-128` | 5.11 dB | 7.33 dB | -43.4% | -37.6% | -41.6% | information only |

**The pass depends on the floor.** At -60 dB neither gating codec reaches 20%. Most of the measured gain is therefore in
very quiet treble, 60 dB or more below the loudest bin. This spike has no evidence that anyone hears it.

**The band below 10 kHz and the SNR get slightly worse on average.** For AAC the SNR drops on every clip. A negative change
is a loss:

| Codec | LSD below 10 kHz, lossy / restored | Change | SNR, lossy / restored | Clips worse at the -60 dB floor / below 10 kHz / in SNR |
|---|---|---|---|---|
| `aac-128` | 4.59 / 4.68 dB | -1.8% | 17.07 / 15.97 dB | 16 / 18 / 20 of 20 |
| `mp3-128` | 4.39 / 4.45 dB | -1.3% | 17.74 / 17.60 dB | 6 / 13 / 10 of 20 |
| `opus-128` | 3.49 / 6.62 dB | -89.8% | 17.99 / 14.31 dB | 20 / 20 / 20 of 20 |

Opus gets worse on every measure, so Apollo must not run on Opus input.

Limits of these numbers:
- Training overlap: Apollo was trained on MUSDB18-HQ and MoisesDB, and the paper (https://arxiv.org/abs/2409.08514) names no
  split. It may have seen these songs, so read the gains as an upper bound.
- Training used MP3 only, 24 to 128 kbps. AAC and Opus are outside it, and the paper does not test them.
- ffmpeg's encoders stand in for YouTube's, which may cut and shape the treble differently.
- The planned blind test is weak as well: one listener and 10 pairs. Guessing gives 7 of 10 or better about 17% of the time.

## ONNX error

From `parity.json`: 3 of 20 `aac-128` clips and 8 of 20 `mp3-128` clips are over 1e-3. The worst is `mp3-128` clip 13.

A diagnosis on 5 of the 40 clip and codec pairs (4 `mp3-128`, 1 `aac-128`, the worst of each codec included) compared
the parts. Largest sample difference over those 5:

| Comparison | Max |
|---|---|
| ONNX Runtime against PyTorch, same float64 STFT as input | 3.36e-06 |
| ONNX Runtime with a float64 STFT, against an all-float64 run | 2.31e-06 |
| The PyTorch float32 reference, against the same all-float64 run | 1.44e-02 |
| PyTorch against the reference, with the STFT computed in float32 on the CPU instead of the GPU | 4.08e-02 |

- **The export agrees with PyTorch** when both get the same spectrum. On these 5 pairs the gate is failed by the float32 STFT
  inside the reference, not by the ONNX file. The other 35 were not diagnosed.
- **Cause:** Apollo divides each frequency band by its own level. In a nearly silent band, such as MP3 above its cutoff, that
  turns STFT rounding noise into real input for the network.
- **It is still a property of the model.** PyTorch alone moves by more than 1e-3 when only the STFT rounding changes.
  `sstem-dsp` also computes its STFT in float32, so a Rust version could miss a 1e-3 limit too. That was not measured.

The gate was fixed in advance and stays failed. Changing it is the owner's decision, for a later loop.

The diagnosis is not a committed script, so the commands above do not repeat it. Its output is
`scratch/upscale/parity-diagnosis/results.txt`, next to the three one-off scripts that made it; their paths need editing to run
again.

## AAC against Opus

From `codecs.json`, against the originals, mean of 20 clips (cutoff: median). LSD in dB, lower is better. Level is codec
minus original in dB, so negative means lost energy.

| Codec | Real kbps | Cutoff | LSD 0-5 kHz | 5-10 | 10-16 | 16-20 | Level 0-5 kHz | 5-10 | 10-16 | 16-20 |
|---|---|---|---|---|---|---|---|---|---|---|
| `aac-128` | 131.8 | 17.25 kHz | 3.87 | 5.08 | 5.28 | 11.24 | -0.06 | -0.06 | -0.05 | -4.15 |
| `mp3-128` | 128.7 | 16.75 kHz | 3.33 | 5.19 | 6.50 | 13.31 | -0.44 | -0.07 | -0.07 | -11.82 |
| `opus-128` | 134.9 | 20.25 kHz | 3.17 | 3.72 | 4.41 | 5.86 | 0.00 | +0.01 | 0.00 | +0.11 |

On 6 of the 20 clips no codec shows a cutoff; those count as 22.05 kHz in the median.

Opus is closer to the original in every band. The gap is widest from 16 to 20 kHz: AAC loses 4.2 dB there, Opus none.

**Recommendation: keep taking AAC first in `source.rs`.** sstem decodes AAC itself, while Opus needs ffmpeg on the user's
machine, and plain `bestaudio` failed every YouTube link without it (`docs/decisions.md`, 2026-12-22). Up to 16 kHz AAC
keeps its level within 0.1 dB. Look again if sstem gains its own Opus decoder; then measure stem quality (SDR) from both
sources, which this table does not show.

## Licence

A reading of the licence, not legal advice.

- Code and weights are both CC BY-SA 4.0. Commercial use is allowed, with attribution and a note of changes.
- A converted ONNX file is an adaptation of the weights. Sharing it means sharing it under CC BY-SA 4.0 or a compatible
  licence, not under sstem's MIT or Apache-2.0. Apollo's code must not be copied into this repo.
- `AGENTS.md` allows hosting only weights with a permissive licence. Share-alike is not on the accepted list in
  `docs/models.md`, so hosting the ONNX file needs an owner decision.
- The training data is a separate question. MUSDB18-HQ is for educational, non-commercial use
  (https://zenodo.org/records/3338373). Whether that reaches the weights is not settled here.

## What would have to change to try again

1. The owner decides what the error gate should compare: for example both sides on the same spectrum, or a float64 reference.
   The Rust STFT then has to pass it too.
2. The full error run, speed and VRAM are measured under that gate.
3. The blind test passes. With almost no gain at -60 dB for AAC, this is the evidence that matters most.
4. The owner accepts CC BY-SA 4.0 weights, or a permissively licensed model takes Apollo's place.

My advice: do not reopen this for the error gate alone. The weak gain at -60 dB and the lower SNR are the better reasons to wait.

## For loop 16

`docs/backlog.md`, "Beat UVR", replace item 1 with:

```markdown
1. Restore lossy audio: Apollo is a no-go (loop 15, `docs/upscale-spike.md`): ONNX error 1.44e-02 against 1e-3, and the treble gain nearly vanishes at a -60 dB floor. Retry needs an owner decision on the error gate, a passed blind test and a yes to CC BY-SA 4.0 weights. AudioSR not evaluated (P28)
```

`AGENTS.md`, Layout table, after `tools/catalog`:

```markdown
| `tools/upscale` | (Python, uv) | dev-only spike: Apollo for "restore lossy audio", LSD and ONNX error gates, codec comparison. Never shipped |
```

## Clips

Track names and start times only; the audio is never committed or published. Max error is from `parity.json`.

| # | Track | Start | Max error `aac-128` | Max error `mp3-128` |
|---|---|---|---|---|
| 01 | Side Effects Project - Sing With Me | 107 s | 7.79e-04 | 7.10e-03 |
| 02 | Tom McKenzie - Directions | 106 s | 6.05e-04 | 5.71e-04 |
| 03 | BKS - Bulldozer | 34 s | 1.34e-04 | 2.85e-03 |
| 04 | Buitraker - Revo X | 193 s | 4.42e-04 | 8.47e-04 |
| 05 | PR - Oh No | 45 s | 3.56e-04 | 5.03e-04 |
| 06 | We Fell From The Sky - Not You | 130 s | 1.27e-03 | 4.12e-03 |
| 07 | The Long Wait - Dark Horses | 162 s | 2.25e-04 | 1.10e-03 |
| 08 | Motor Tapes - Shore | 175 s | 1.05e-03 | 2.40e-04 |
| 09 | Nerve 9 - Pray For The Rain | 238 s | 1.09e-03 | 3.78e-04 |
| 10 | Enda Reilly - Cur An Long Ag Seol | 169 s | 2.54e-04 | 4.68e-04 |
| 11 | Speak Softly - Broken Man | 96 s | 2.28e-05 | 2.64e-04 |
| 12 | BKS - Too Much | 169 s | 1.87e-04 | 2.64e-04 |
| 13 | Sambasevam Shanmugam - Kaathaadi | 47 s | 1.94e-04 | 1.44e-02 |
| 14 | Little Chicago's Finest - My Own | 134 s | 2.36e-04 | 2.41e-04 |
| 15 | The Mountaineering Club - Mallory | 200 s | 3.44e-04 | 7.71e-03 |
| 16 | The Doppler Shift - Atrophy | 167 s | 3.17e-04 | 2.58e-04 |
| 17 | Louis Cressy Band - Good Time | 192 s | 1.41e-04 | 8.13e-04 |
| 18 | Georgia Wonder - Siren | 362 s | 2.06e-04 | 2.08e-04 |
| 19 | Juliet's Rescue - Heartbeats | 125 s | 7.32e-04 | 7.55e-03 |
| 20 | The Easton Ellises (Baumi) - SDRNR | 78 s | 6.19e-04 | 2.69e-03 |
