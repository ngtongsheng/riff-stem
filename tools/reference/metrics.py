"""Metrics shared by the reference scripts (D4)."""

import numpy as np


def snr_db(reference: np.ndarray, estimate: np.ndarray) -> float:
    """10*log10(sum(ref^2) / sum((ref - est)^2)) over all channels."""
    ref = reference.astype(np.float64)
    err = ref - estimate.astype(np.float64)
    return float(10 * np.log10(np.sum(ref**2) / max(np.sum(err**2), 1e-300)))


def median_track_sdr(
    truth: np.ndarray, estimate: np.ndarray, offsets: list[dict]
) -> tuple[float | None, int]:
    """Median per-track SDR against ground truth; tracks with a silent reference stem are skipped.

    Returns (median, skipped_count).
    """
    scores, skipped = [], 0
    for track in offsets:
        ref = truth[track["start"] : track["end"]]
        if not np.any(ref):
            skipped += 1
            continue
        scores.append(snr_db(ref, estimate[track["start"] : track["end"]]))
    return (float(np.median(scores)) if scores else None), skipped
