"""AAC, MP3 and Opus at 128 kbps against the originals of the clip list: what each codec loses, by band."""

import json

import numpy as np
import soundfile as sf

from clips import read_scored
from paths import CLIPS, CLIPS_JSON, UPSCALE
from spectra import RATE, band_level_db, lsd, power_spectrum

BANDS = {"0-5": (0, 5_000), "5-10": (5_000, 10_000), "10-16": (10_000, 16_000), "16-20": (16_000, 20_000)}
CUTOFF_STEP_HZ = 250
CUTOFF_DROP_DB = 20.0
# Bands of the original this far under its total level hold nothing a codec could lose.
CONTENT_FLOOR_DB = -80.0


def cutoff_hz(reference: np.ndarray, estimate: np.ndarray) -> int:
    """Frequency above which the estimate stays more than 20 dB below the reference; Nyquist if nowhere.

    Takes the two power spectra.
    """
    total = band_level_db(reference, (0, RATE))
    cutoff = RATE // 2
    for low in reversed(range(0, RATE // 2, CUTOFF_STEP_HZ)):
        band = (low, low + CUTOFF_STEP_HZ)
        original = band_level_db(reference, band)
        if original < total + CONTENT_FLOOR_DB:
            continue
        if original - band_level_db(estimate, band) <= CUTOFF_DROP_DB:
            break
        cutoff = low
    return cutoff


def measure(clip: dict, codec: str) -> dict:
    version = clip["versions"][codec]
    reference = read_scored(CLIPS / clip["original"]["file"])
    estimate = read_scored(CLIPS / version["file"])
    powers = power_spectrum(reference), power_spectrum(estimate)
    seconds = sf.info(CLIPS / clip["original"]["file"]).duration
    return {
        "id": clip["id"],
        "bands": {
            name: {
                "lsd_db": lsd(reference, estimate, band),
                "level_error_db": band_level_db(powers[1], band) - band_level_db(powers[0], band),
            }
            for name, band in BANDS.items()
        },
        "cutoff_hz": cutoff_hz(*powers),
        "bitrate_kbps": (CLIPS / version["encoded"]).stat().st_size * 8 / seconds / 1000,
    }


def summarise(rows: list[dict]) -> dict:
    def mean(values) -> float:
        return float(np.mean(list(values)))

    return {
        "bands": {
            name: {key: mean(row["bands"][name][key] for row in rows) for key in ("lsd_db", "level_error_db")}
            for name in BANDS
        },
        "cutoff_hz": float(np.median([row["cutoff_hz"] for row in rows])),
        "bitrate_kbps": mean(row["bitrate_kbps"] for row in rows),
        "clips": rows,
    }


def table(codecs: dict) -> str:
    columns = ["codec", "kbps", "cutoff kHz"]
    columns += [f"LSD {name}" for name in BANDS] + [f"level {name}" for name in BANDS]
    lines = [f"| {' | '.join(columns)} |", "|---" * len(columns) + "|"]
    for codec, row in codecs.items():
        cells = [codec, f"{row['bitrate_kbps']:.1f}", f"{row['cutoff_hz'] / 1000:.2f}"]
        cells += [f"{row['bands'][name]['lsd_db']:.2f}" for name in BANDS]
        cells += [f"{row['bands'][name]['level_error_db']:+.2f}" for name in BANDS]
        lines.append(f"| {' | '.join(cells)} |")
    return "\n".join(lines)


def main() -> None:
    manifest = json.loads(CLIPS_JSON.read_text(encoding="utf-8"))
    codecs = {codec: summarise([measure(clip, codec) for clip in manifest["clips"]]) for codec in manifest["codecs"]}
    out = UPSCALE / "codecs.json"
    out.write_text(json.dumps({"codecs": codecs}, indent=2, allow_nan=False) + "\n", encoding="utf-8", newline="\n")
    print(table(codecs))


if __name__ == "__main__":
    main()
