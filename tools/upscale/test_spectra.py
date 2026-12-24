import unittest

import numpy as np
import torch

import spectra

RATE = spectra.RATE


def noise(samples: int = RATE, seed: int = 0) -> np.ndarray:
    return np.random.default_rng(seed).standard_normal((2, samples)) * 0.1


def tone(frequency: float, amplitude: float = 0.5) -> np.ndarray:
    """A cosine near `frequency` that reflect padding continues without a click, so none of it leaks into the band."""
    half_periods = round(2 * frequency * (RATE - 1) / RATE)
    return np.tile(amplitude * np.cos(np.pi * half_periods * np.arange(RATE) / (RATE - 1)), (2, 1))


class LsdTest(unittest.TestCase):
    def test_itself_is_zero(self):
        signal = noise()
        self.assertEqual(spectra.lsd(signal, signal), 0.0)

    def test_gain_of_two_is_6_02_db(self):
        signal = noise()
        self.assertAlmostEqual(spectra.lsd(signal, 2 * signal), 20 * np.log10(2), places=4)

    def test_content_outside_the_band_does_not_count(self):
        signal = noise()
        self.assertLess(spectra.lsd(signal, signal + tone(3000)), 0.01)

    def test_floor_clips(self):
        loud = tone(1000)
        reference = loud + 1e-6 * noise(seed=1)
        estimate = loud + 1e-6 * noise(seed=2)
        self.assertAlmostEqual(spectra.lsd(reference, estimate), 0.0, places=6)
        self.assertGreater(spectra.lsd(reference, estimate, floor_db=-200), 1.0)


class BandLevelTest(unittest.TestCase):
    def test_gain_of_two_adds_6_02_db(self):
        signal = noise()
        band = (10_000, 16_000)
        louder, original = spectra.power_spectrum(2 * signal), spectra.power_spectrum(signal)
        difference = spectra.band_level_db(louder, band) - spectra.band_level_db(original, band)
        self.assertAlmostEqual(difference, 20 * np.log10(2), places=6)


class TorchParityTest(unittest.TestCase):
    N_FFT, HOP, SAMPLES = 882, 441, 20_000 + 440

    def torch_stft(self, signal: np.ndarray) -> torch.Tensor:
        window = torch.hann_window(self.N_FFT, periodic=True, dtype=torch.float64)
        return torch.stft(
            torch.from_numpy(signal),
            self.N_FFT,
            hop_length=self.HOP,
            window=window,
            center=True,
            pad_mode="reflect",
            return_complex=True,
        )

    def test_stft_matches_torch(self):
        signal = noise(self.SAMPLES)
        ours = spectra.stft(signal, self.N_FFT, self.HOP)
        theirs = self.torch_stft(signal).numpy()
        self.assertEqual(ours.shape, theirs.shape)
        self.assertLess(np.abs(ours - theirs).max(), 1e-5)

    def test_istft_matches_torch(self):
        # A changed spectrum, as a network returns it: no signal has exactly this STFT.
        spectrum = self.torch_stft(noise(self.SAMPLES)) * self.torch_stft(noise(self.SAMPLES, seed=1))
        window = torch.hann_window(self.N_FFT, periodic=True, dtype=torch.float64)
        theirs = torch.istft(
            spectrum, self.N_FFT, hop_length=self.HOP, window=window, center=True, length=self.SAMPLES
        ).numpy()
        ours = spectra.istft(spectrum.numpy(), self.N_FFT, self.HOP, self.SAMPLES)
        self.assertEqual(ours.shape, theirs.shape)
        self.assertLess(np.abs(ours - theirs).max(), 1e-5)

    def test_round_trip(self):
        signal = noise(self.SAMPLES)
        spectrum = spectra.stft(signal, self.N_FFT, self.HOP)
        back = spectra.istft(spectrum, self.N_FFT, self.HOP, self.SAMPLES)
        self.assertLess(np.abs(back - signal).max(), 1e-5)


if __name__ == "__main__":
    unittest.main()
