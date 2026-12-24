"""Twenty 10 s clips of the MUSDB18-HQ test set and their lossy versions (D4, D6).

Each file is a 12 s cut with 1 s of margin on both sides; scores use the inner 10 s.
"""

import hashlib
import json
import random
import subprocess
import sys
from pathlib import Path

import numpy as np
import soundfile as sf

from paths import CLIPS, CLIPS_JSON, TEST_SET
from spectra import RATE, band_bins, power_spectrum

SEED = 15
COUNT = 20
WINDOW_S = 10
MARGIN_S = 1
EDGE_S = 2
SEARCH_BAND = (10_000, 20_000)
TREBLE_BAND = (16_000, 20_000)
TREBLE_MIN_DB = -70.0
MAX_SHIFT = RATE // 10
BITEXACT = ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact"]
SOXR = "resampler=soxr:precision=28"
# name: (file suffix, encoder arguments, decoder arguments)
CODECS = {
    "aac-128": ("m4a", ["-c:a", "aac", "-b:a", "128k"], []),
    "mp3-128": ("mp3", ["-c:a", "libmp3lame", "-b:a", "128k"], []),
    "opus-128": (
        "opus",
        ["-af", f"aresample=48000:{SOXR}", "-c:a", "libopus", "-b:a", "128k"],
        ["-af", f"aresample={RATE}:{SOXR}"],
    ),
}


def ffmpeg(*arguments: object) -> None:
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y", *map(str, arguments)]
    subprocess.run(command, check=True)


def read(path: Path) -> np.ndarray:
    """(channels, samples) float32."""
    audio, rate = sf.read(path, dtype="float32", always_2d=True)
    if rate != RATE:
        raise ValueError(f"{path}: {rate} Hz, expected {RATE}")
    return audio.T


def write(path: Path, audio: np.ndarray) -> None:
    sf.write(path, audio.T, RATE, subtype="FLOAT")


def read_scored(path: Path) -> np.ndarray:
    """The inner 10 s of a clip file."""
    return read(path)[:, MARGIN_S * RATE : (MARGIN_S + WINDOW_S) * RATE]


def sample_sha256(path: Path) -> str:
    """Hash of the samples, not the file: a float WAV header carries its write time."""
    return hashlib.sha256(read(path).tobytes()).hexdigest()


def treble_window(mixture: np.ndarray) -> int | None:
    """Start second of the window with the most 10 to 20 kHz energy, or None if the track is too short."""
    seconds = mixture.shape[1] // RATE
    bins = band_bins(SEARCH_BAND)
    energy = [power_spectrum(mixture[:, s * RATE : (s + 1) * RATE])[:, bins].sum() for s in range(seconds)]
    last = (mixture.shape[1] - (WINDOW_S + EDGE_S) * RATE) // RATE
    if last < EDGE_S:
        return None
    return max(range(EDGE_S, last + 1), key=lambda start: sum(energy[start : start + WINDOW_S]))


def treble_db(window: np.ndarray) -> float:
    """16 to 20 kHz power relative to the window's total power."""
    power = power_spectrum(window)
    return float(10 * np.log10(max(power[:, band_bins(TREBLE_BAND)].sum() / max(power.sum(), 1e-20), 1e-20)))


def select() -> tuple[list[tuple[str, int, np.ndarray]], list[dict]]:
    """The first COUNT tracks, in shuffled order, that have treble to test: (track, start, 12 s cut)."""
    tracks = sorted(path.name for path in TEST_SET.iterdir() if path.is_dir())
    random.Random(SEED).shuffle(tracks)
    chosen, left_out = [], []
    for track in tracks:
        mixture = read(TEST_SET / track / "mixture.wav")
        start = treble_window(mixture)
        if start is None:
            left_out.append({"track": track, "reason": "shorter than the window and its edges"})
            continue
        level = treble_db(mixture[:, start * RATE : (start + WINDOW_S) * RATE])
        if level <= TREBLE_MIN_DB:
            left_out.append({"track": track, "reason": f"16-20 kHz at {level:.1f} dB, no treble to test"})
            continue
        cut = mixture[:, (start - MARGIN_S) * RATE : (start + WINDOW_S + MARGIN_S) * RATE]
        chosen.append((track, start, cut.copy()))
        if len(chosen) == COUNT:
            return chosen, left_out
    sys.exit(f"only {len(chosen)} of {len(tracks)} tracks have treble, need {COUNT}")


def delay(reference: np.ndarray, decoded: np.ndarray) -> int:
    """Whole samples by which `decoded` lags `reference`, from their cross-correlation."""
    a, b = reference.mean(axis=0), decoded.mean(axis=0)
    size = 1 << (len(a) + len(b)).bit_length()
    correlation = np.fft.irfft(np.fft.rfft(b, size) * np.conj(np.fft.rfft(a, size)), size)
    lags = np.arange(-MAX_SHIFT, MAX_SHIFT + 1)
    return int(lags[np.argmax(correlation[lags])])


def align(decoded: np.ndarray, shift: int, length: int) -> np.ndarray:
    """Removes `shift` samples of delay and returns exactly `length` samples."""
    moved = decoded[:, shift:] if shift >= 0 else np.pad(decoded, ((0, 0), (-shift, 0)))
    return np.pad(moved, ((0, 0), (0, max(length - moved.shape[1], 0))))[:, :length]


def make_version(codec: str, original: Path, length: int) -> dict:
    suffix, encode, decode = CODECS[codec]
    stem = original.name.removesuffix(".original.wav")
    encoded = original.with_name(f"{stem}.{codec}.{suffix}")
    decoded = original.with_name(f"{stem}.{codec}.wav")
    ffmpeg("-i", original, *encode, *BITEXACT, encoded)
    ffmpeg("-i", encoded, *decode, "-c:a", "pcm_f32le", *BITEXACT, decoded)
    reference, audio = read(original), read(decoded)
    shift = delay(reference, audio)
    aligned = align(audio, shift, length)
    write(decoded, aligned)
    return {
        "encoded": encoded.name,
        "file": decoded.name,
        "shift": shift,
        "remaining_shift": delay(reference, aligned),
        "sha256": sample_sha256(decoded),
    }


def main() -> None:
    chosen, left_out = select()
    CLIPS.mkdir(parents=True, exist_ok=True)
    clips = []
    for number, (track, start, cut) in enumerate(chosen, 1):
        original = CLIPS / f"{number:02}.original.wav"
        write(original, cut)
        versions = {codec: make_version(codec, original, cut.shape[1]) for codec in CODECS}
        clips.append(
            {
                "id": f"{number:02}",
                "track": track,
                "start_s": start,
                "original": {"file": original.name, "sha256": sample_sha256(original)},
                "versions": versions,
            }
        )
        shifts = ", ".join(f"{c} {v['shift']}/{v['remaining_shift']}" for c, v in versions.items())
        print(f"{number:02} {start:>4}s shift/remaining: {shifts}  {track}")
    version = subprocess.run(["ffmpeg", "-version"], capture_output=True, text=True, check=True).stdout.splitlines()[0]
    manifest = {
        "seed": SEED,
        "rate": RATE,
        "margin_s": MARGIN_S,
        "window_s": WINDOW_S,
        "ffmpeg": version,
        "codecs": {name: {"encode": encode, "decode": decode} for name, (_, encode, decode) in CODECS.items()},
        "clips": clips,
        "left_out": left_out,
    }
    CLIPS_JSON.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(clips)} clips, {len(left_out)} tracks left out, wrote {CLIPS_JSON}")


if __name__ == "__main__":
    main()
