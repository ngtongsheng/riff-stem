"""STFT, iSTFT, log-spectral distance (D7) and band levels. NumPy only: the ONNX Runtime script imports it too.

Signals are (..., samples) arrays; spectra are (..., bins, frames).
"""

import numpy as np

RATE = 44100
LSD_N_FFT = 2048
LSD_HOP = 512
LSD_BAND = (10_000, 20_000)
LSD_FLOOR_DB = -80.0


def _hann(n_fft: int) -> np.ndarray:
    """Periodic Hann window, as torch.hann_window."""
    return np.hanning(n_fft + 1)[:-1]


def stft(signal: np.ndarray, n_fft: int, hop: int) -> np.ndarray:
    """torch.stft with a periodic Hann window, center=True and reflect padding."""
    pad = [(0, 0)] * (signal.ndim - 1) + [(n_fft // 2, n_fft // 2)]
    padded = np.pad(signal, pad, mode="reflect")
    frames = np.lib.stride_tricks.sliding_window_view(padded, n_fft, axis=-1)[..., ::hop, :]
    return np.swapaxes(np.fft.rfft(frames * _hann(n_fft)), -1, -2)


def istft(spectrum: np.ndarray, n_fft: int, hop: int, length: int) -> np.ndarray:
    """torch.istft of the same settings, cut to `length` samples."""
    window = _hann(n_fft)
    frames = np.fft.irfft(np.swapaxes(spectrum, -1, -2), n=n_fft) * window
    count = frames.shape[-2]
    signal = np.zeros(frames.shape[:-2] + (n_fft + hop * (count - 1),))
    envelope = np.zeros(signal.shape[-1])
    for index in range(count):
        span = slice(index * hop, index * hop + n_fft)
        signal[..., span] += frames[..., index, :]
        envelope[span] += window**2
    keep = slice(n_fft // 2, min(n_fft // 2 + length, signal.shape[-1]))
    out = signal[..., keep] / envelope[keep]
    missing = [(0, 0)] * (out.ndim - 1) + [(0, length - out.shape[-1])]
    return np.pad(out, missing)


def power_spectrum(signal: np.ndarray) -> np.ndarray:
    """Power of the analysis STFT of D7 (Hann 2048, hop 512)."""
    return np.abs(stft(signal, LSD_N_FFT, LSD_HOP)) ** 2


def band_bins(band: tuple[float, float], rate: int = RATE) -> np.ndarray:
    """Mask of the power_spectrum bins with low <= frequency < high."""
    frequencies = np.fft.rfftfreq(LSD_N_FFT, 1 / rate)
    return (frequencies >= band[0]) & (frequencies < band[1])


def lsd(
    reference: np.ndarray,
    estimate: np.ndarray,
    band: tuple[float, float] = LSD_BAND,
    floor_db: float = LSD_FLOOR_DB,
    rate: int = RATE,
) -> float:
    """Log-spectral distance in dB, mean over frames and channels (D7).

    The floor is relative to the reference's strongest bin, over all frequencies.
    """
    ref = power_spectrum(reference)
    est = power_spectrum(estimate)
    floor = ref.max() * 10 ** (floor_db / 10)
    bins = band_bins(band, rate)
    levels = [10 * np.log10(np.maximum(power[..., bins, :], floor)) for power in (ref, est)]
    return float(np.mean(np.sqrt(np.mean((levels[0] - levels[1]) ** 2, axis=-2))))


def band_level_db(power: np.ndarray, band: tuple[float, float], rate: int = RATE) -> float:
    """Mean of a power_spectrum over the band's bins, its frames and channels, in dB."""
    return float(10 * np.log10(max(power[..., band_bins(band, rate), :].mean(), 1e-20)))
