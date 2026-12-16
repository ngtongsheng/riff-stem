"""Build the eval clip (D3): first 10 MUSDB18 test-subset 7 s previews, concatenated.

Writes scratch/eval/{mix,vocals,accompaniment}.wav (44.1 kHz stereo f32) and offsets.json.
Run from the repo root: uv run --project tools/reference python tools/reference/eval_clip.py
"""

import json
from pathlib import Path

import musdb
import numpy as np
import soundfile as sf

REPO = Path(__file__).resolve().parents[2]
PREVIEW_DIR = REPO / "scratch" / "musdb-preview"
EVAL_DIR = REPO / "scratch" / "eval"
TRACK_COUNT = 10
SAMPLE_RATE = 44100


def main() -> None:
    db = musdb.DB(root=str(PREVIEW_DIR), download=True, subsets="test")
    tracks = db.tracks[:TRACK_COUNT]
    if len(tracks) < TRACK_COUNT:
        raise SystemExit(f"expected {TRACK_COUNT} test previews, found {len(tracks)}")

    mixes, vocals, accomp, offsets = [], [], [], []
    cursor = 0
    for track in tracks:
        if track.rate != SAMPLE_RATE:
            raise SystemExit(f"{track.name}: sample rate {track.rate}, expected {SAMPLE_RATE}")
        mix = track.audio.astype(np.float32)
        voc = track.targets["vocals"].audio.astype(np.float32)
        acc = track.targets["accompaniment"].audio.astype(np.float32)
        length = mix.shape[0]
        offsets.append({"name": track.name, "start": cursor, "end": cursor + length})
        cursor += length
        mixes.append(mix)
        vocals.append(voc)
        accomp.append(acc)

    EVAL_DIR.mkdir(parents=True, exist_ok=True)
    for name, parts in (("mix", mixes), ("vocals", vocals), ("accompaniment", accomp)):
        sf.write(EVAL_DIR / f"{name}.wav", np.concatenate(parts), SAMPLE_RATE, subtype="FLOAT")
    (EVAL_DIR / "offsets.json").write_text(
        json.dumps({"sample_rate": SAMPLE_RATE, "total_samples": cursor, "tracks": offsets}, indent=2)
    )
    print(f"wrote {EVAL_DIR}: {cursor} samples ({cursor / SAMPLE_RATE:.1f} s), {len(offsets)} tracks")


if __name__ == "__main__":
    main()
