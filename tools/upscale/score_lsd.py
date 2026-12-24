"""The high-band LSD gate (D7): is each restored clip closer to its original than the lossy one? CPU only."""

import json

import numpy as np

from clips import read_scored
from paths import CLIPS, CLIPS_JSON, RESTORED, UPSCALE
from spectra import LSD_BAND, LSD_FLOOR_DB, RATE, lsd

GATE_CODECS = ("aac-128", "mp3-128")
GATE_IMPROVEMENT = 0.20
GATE_ROW = "10-20k"
# name: (band, floor in dB under the reference's strongest bin). Only GATE_ROW decides.
LSD_ROWS = {
    GATE_ROW: (LSD_BAND, LSD_FLOOR_DB),
    "floor -60": (LSD_BAND, -60.0),
    "floor -100": (LSD_BAND, -100.0),
    "below 10k": ((0, 10_000), LSD_FLOOR_DB),
}


def snr_db(reference: np.ndarray, estimate: np.ndarray) -> float:
    reference = reference.astype(np.float64)
    return float(10 * np.log10(np.sum(reference**2) / max(np.sum((reference - estimate) ** 2), 1e-20)))


def measure(clip: dict, codec: str) -> dict:
    reference = read_scored(CLIPS / clip["original"]["file"])
    estimates = {
        "lossy": read_scored(CLIPS / clip["versions"][codec]["file"]),
        "restored": read_scored(RESTORED / codec / f"{clip['id']}.wav"),
    }
    row = {"id": clip["id"]}
    for kind, estimate in estimates.items():
        row[kind] = {name: lsd(reference, estimate, band, floor) for name, (band, floor) in LSD_ROWS.items()}
        row[kind]["snr_db"] = snr_db(reference, estimate)
    return row


def summarise(codec: str, clips: list[dict]) -> dict:
    mean = {
        kind: {name: float(np.mean([clip[kind][name] for clip in clips])) for name in clips[0][kind]}
        for kind in ("lossy", "restored")
    }
    improvement = {name: 1 - mean["restored"][name] / mean["lossy"][name] for name in LSD_ROWS}
    gate = "information"
    if codec in GATE_CODECS:
        gate = "pass" if improvement[GATE_ROW] >= GATE_IMPROVEMENT else "fail"
    return {"gate": gate, "improvement": improvement, "mean": mean, "clips": clips}


def table(codecs: dict) -> str:
    columns = ["codec", "LSD lossy", "LSD restored", "improvement", "gate"]
    columns += [f"improvement {name}" for name in LSD_ROWS if name != GATE_ROW]
    columns += ["SNR lossy", "SNR restored"]
    lines = [f"| {' | '.join(columns)} |", "|---" * len(columns) + "|"]
    for codec, row in codecs.items():
        cells = [codec, f"{row['mean']['lossy'][GATE_ROW]:.3f}", f"{row['mean']['restored'][GATE_ROW]:.3f}"]
        cells += [f"{row['improvement'][GATE_ROW]:+.1%}", row["gate"]]
        cells += [f"{row['improvement'][name]:+.1%}" for name in LSD_ROWS if name != GATE_ROW]
        cells += [f"{row['mean'][kind]['snr_db']:.2f}" for kind in ("lossy", "restored")]
        lines.append(f"| {' | '.join(cells)} |")
    return "\n".join(lines)


def main() -> None:
    manifest = json.loads(CLIPS_JSON.read_text(encoding="utf-8"))
    codecs = {
        codec: summarise(codec, [measure(clip, codec) for clip in manifest["clips"]]) for codec in manifest["codecs"]
    }
    result = {
        "rate": RATE,
        "rows": {name: {"band_hz": band, "floor_db": floor} for name, (band, floor) in LSD_ROWS.items()},
        "gate": {"row": GATE_ROW, "codecs": GATE_CODECS, "min_improvement": GATE_IMPROVEMENT},
        "codecs": codecs,
    }
    text = json.dumps(result, indent=2, allow_nan=False) + "\n"
    (UPSCALE / "lsd.json").write_text(text, encoding="utf-8", newline="\n")
    markdown = table(codecs)
    (UPSCALE / "lsd.md").write_text(markdown + "\n", encoding="utf-8", newline="\n")
    print(markdown)
    for codec, row in codecs.items():
        print(f"{codec} gate: {row['gate']}")
    if all(codecs[codec]["gate"] == "fail" for codec in GATE_CODECS):
        print("no-go, LSD")


if __name__ == "__main__":
    main()
