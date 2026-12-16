"""DSP goldens (D8): STFT/iSTFT and chunk/overlap-add with a deterministic gain network.

Committed set (scaled-down parameters, < 300 KB) -> fixtures/golden/dsp/
Model-size set (real Mel-Band Roformer parameters) -> scratch/golden/

All tensors are raw little-endian float32, row-major; shapes are listed in params.json.
The chunk/overlap-add maths is re-implemented here and checked against audio-separator's own
MDXCSeparator.demix with the same stub network (>= 90 dB SNR), once per parameter set.

    uv run --project tools/reference python tools/reference/goldens.py
"""

import json
import logging
import os
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MODEL_DIR = REPO / "scratch" / "models" / "audio-separator"
MODEL_FILE = "vocals_mel_band_roformer.ckpt"

# Goldens are CPU-only and must not wake the GPU or the AI stack.
os.environ["CUDA_VISIBLE_DEVICES"] = "-1"
os.environ["TQDM_DISABLE"] = "1"

import numpy as np  # noqa: E402
import torch  # noqa: E402
from audio_separator.separator import Separator  # noqa: E402
from scipy import signal as sp_signal  # noqa: E402
from torch import nn  # noqa: E402

from metrics import snr_db  # noqa: E402

SAMPLE_RATE = 44100
CHANNELS = 2
MIN_PARITY_DB = 90.0


@dataclass(frozen=True)
class GoldenSet:
    name: str
    out_dir: Path
    n_fft: int
    hop: int
    dim_t: int  # frames per chunk; chunk samples = hop * (dim_t - 1)
    signal_len: int
    stft_len: int  # samples fed to the STFT/iSTFT goldens
    overlaps: tuple[int, ...]

    @property
    def chunk_size(self) -> int:
        return self.hop * (self.dim_t - 1)

    @property
    def freq_bins(self) -> int:
        return self.n_fft // 2 + 1


SETS = (
    GoldenSet("scaled", REPO / "fixtures" / "golden" / "dsp", 256, 64, 129, 10600, 512, (1, 4)),
    GoldenSet("model", REPO / "scratch" / "golden", 2048, 441, 1101, 882000, 22050, (1, 4)),
)


def synth_signal(length: int) -> np.ndarray:
    """Stereo sines plus noise, fixed seed. Shape (2, length), float32, peak < 0.9."""
    rng = np.random.default_rng(20261216)
    t = np.arange(length, dtype=np.float64) / SAMPLE_RATE
    left = 0.30 * np.sin(2 * np.pi * 220 * t) + 0.20 * np.sin(2 * np.pi * 1375 * t + 0.4)
    right = 0.28 * np.sin(2 * np.pi * 330 * t + 1.1) + 0.18 * np.sin(2 * np.pi * 2410 * t)
    noise = rng.standard_normal((2, length)) * 0.05
    return (np.stack([left, right]) + noise).astype(np.float32)


def gain(rows: int, frames: int) -> np.ndarray:
    """g(f, t) = 0.5 + 0.4 * sin(0.37 f + 0.11 t); f is the model-layout row (freq*2 + channel)."""
    f = np.arange(rows, dtype=np.float64)[:, None]
    t = np.arange(frames, dtype=np.float64)[None, :]
    return (0.5 + 0.4 * np.sin(0.37 * f + 0.11 * t)).astype(np.float32)


def to_model_layout(spec: torch.Tensor) -> torch.Tensor:
    """(channels, freq, time, 2) real view -> (freq*channels, time, 2), row = freq*channels + channel."""
    channels, freq, time, _ = spec.shape
    return spec.permute(1, 0, 2, 3).reshape(freq * channels, time, 2)


def from_model_layout(rows: torch.Tensor, channels: int) -> torch.Tensor:
    freq_channels, time, _ = rows.shape
    return rows.reshape(freq_channels // channels, channels, time, 2).permute(1, 0, 2, 3)


def stft_model_layout(wave: torch.Tensor, n_fft: int, hop: int) -> torch.Tensor:
    """Same call the model makes: periodic Hann, center=True, reflect pad, not normalised."""
    spec = torch.stft(
        wave, n_fft=n_fft, hop_length=hop, win_length=n_fft, window=torch.hann_window(n_fft),
        center=True, return_complex=True,
    )
    return to_model_layout(torch.view_as_real(spec))


def istft_from_model_layout(rows: torch.Tensor, n_fft: int, hop: int, channels: int) -> torch.Tensor:
    spec = torch.view_as_complex(from_model_layout(rows, channels).contiguous())
    return torch.istft(spec, n_fft=n_fft, hop_length=hop, win_length=n_fft, window=torch.hann_window(n_fft))


def gain_network(chunk: torch.Tensor, n_fft: int, hop: int) -> torch.Tensor:
    """(channels, samples) -> (channels, samples): STFT, per-bin per-frame gain, iSTFT."""
    rows = stft_model_layout(chunk, n_fft, hop)
    g = torch.from_numpy(gain(rows.shape[0], rows.shape[1]))
    return istft_from_model_layout(rows * g[:, :, None], n_fft, hop, chunk.shape[0])


class StubModel(nn.Module):
    """Stands in for the Roformer inside audio-separator's demix: (1, 2, L) -> (1, 2, L)."""

    def __init__(self, n_fft: int, hop: int) -> None:
        super().__init__()
        self.n_fft, self.hop = n_fft, hop
        self.anchor = nn.Parameter(torch.zeros(1))  # demix reads next(model.parameters()).device

    def forward(self, raw_audio: torch.Tensor) -> torch.Tensor:
        return gain_network(raw_audio[0], self.n_fft, self.hop)[None]


def chunk_starts(length: int, chunk_size: int, step: int) -> list[int]:
    """Port of MDXCSeparator._roformer_chunk_starts (audio-separator 0.49.1)."""
    starts: list[int] = []
    for offset in range(0, length, step):
        if offset + chunk_size >= length:
            tail = max(length - chunk_size, 0)
            if not starts or starts[-1] != tail:
                starts.append(tail)
            break
        starts.append(offset)
    return starts


def chunked_overlap_add(wave: np.ndarray, chunk_size: int, overlap: int, network) -> np.ndarray:
    """Port of the Roformer branch of MDXCSeparator.demix: symmetric Hamming weights, divide by summed weights."""
    step = chunk_size // overlap
    window = sp_signal.windows.hamming(chunk_size).astype(np.float32)
    result = np.zeros_like(wave)
    counter = np.zeros_like(wave)
    for start in chunk_starts(wave.shape[1], chunk_size, step):
        out = network(torch.from_numpy(wave[:, start : start + chunk_size])).numpy()
        result[:, start : start + chunk_size] += out * window
        counter[:, start : start + chunk_size] += window
    return result / np.maximum(counter, 1e-10)


def audio_separator_demix(inst, wave: np.ndarray, spec: GoldenSet, overlap: int) -> np.ndarray:
    """Run audio-separator's real demix with the stub network. Only the geometry config is swapped."""
    inst.model_run = StubModel(spec.n_fft, spec.hop)
    inst.model_data_cfgdict.model.stft_hop_length = spec.hop
    inst.model_data_cfgdict.inference.dim_t = spec.dim_t
    inst.overlap = overlap
    sources = inst.demix(wave.copy(), override_model_segment_size=False)
    return sources[inst.model_data_cfgdict.training.target_instrument]


def write_f32(path: Path, array: np.ndarray) -> dict:
    flat = np.ascontiguousarray(array, dtype="<f4")
    flat.tofile(path)
    return {"file": path.name, "shape": list(array.shape)}


def build_set(spec: GoldenSet, inst) -> dict:
    spec.out_dir.mkdir(parents=True, exist_ok=True)
    wave = synth_signal(spec.signal_len)
    files: dict[str, dict] = {"signal": write_f32(spec.out_dir / "signal.f32", wave)}

    head = torch.from_numpy(wave[:, : spec.stft_len])
    rows = stft_model_layout(head, spec.n_fft, spec.hop)
    files["stft_model_layout"] = write_f32(spec.out_dir / "stft_model_layout.f32", rows.numpy())
    g = torch.from_numpy(gain(rows.shape[0], rows.shape[1]))
    recon = istft_from_model_layout(rows * g[:, :, None], spec.n_fft, spec.hop, CHANNELS)
    files["istft_gained"] = write_f32(spec.out_dir / "istft_gained.f32", recon.numpy())

    # Sanity: STFT -> iSTFT with no gain reproduces the input (tests the transform pair itself).
    identity = istft_from_model_layout(rows, spec.n_fft, spec.hop, CHANNELS).numpy()
    identity_db = snr_db(wave[:, : identity.shape[1]], identity)
    if identity_db < MIN_PARITY_DB - 30:
        raise SystemExit(f"{spec.name}: STFT/iSTFT identity SNR only {identity_db:.1f} dB")

    network = lambda chunk: gain_network(chunk, spec.n_fft, spec.hop)  # noqa: E731
    parity: dict[str, float] = {}
    outputs: list[np.ndarray] = []
    for overlap in spec.overlaps:
        mine = chunked_overlap_add(wave, spec.chunk_size, overlap, network)
        theirs = audio_separator_demix(inst, wave, spec, overlap)
        db = snr_db(theirs, mine)
        parity[f"overlap_{overlap}"] = db
        if db < MIN_PARITY_DB:
            raise SystemExit(f"{spec.name} overlap {overlap}: re-implementation vs audio-separator only {db:.1f} dB")
        files[f"chunked_overlap{overlap}"] = write_f32(spec.out_dir / f"chunked_overlap{overlap}.f32", mine)
        outputs.append(mine)
    # Overlap counts that schedule the same chunks would hide overlap-add bugs.
    if any(np.array_equal(outputs[0], other) for other in outputs[1:]):
        raise SystemExit(f"{spec.name}: signal too short, overlap counts give identical chunk schedules")

    return {
        "n_fft": spec.n_fft,
        "hop": spec.hop,
        "dim_t": spec.dim_t,
        "chunk_size": spec.chunk_size,
        "freq_bins": spec.freq_bins,
        "signal_len": spec.signal_len,
        "stft_len": spec.stft_len,
        "stft_frames": int(rows.shape[1]),
        "overlaps": list(spec.overlaps),
        "chunk_starts": {str(o): chunk_starts(spec.signal_len, spec.chunk_size, spec.chunk_size // o) for o in spec.overlaps},
        "files": files,
        "checks": {"stft_istft_identity_snr_db": identity_db, "overlap_add_vs_audio_separator_snr_db": parity},
    }


def load_inference_instance():
    separator = Separator(log_level=logging.WARNING, model_file_dir=str(MODEL_DIR), use_autocast=False)
    separator.load_model(MODEL_FILE)
    return separator.model_instance


SHARED_PARAMS = {
    "model": "vocals_mel_band_roformer.ckpt (KimberleyJSN Mel-Band Roformer vocals, via audio-separator 0.49.1)",
    "sample_rate": SAMPLE_RATE,
    "channels": CHANNELS,
    "spectrogram_layout": {
        "summary": "model tensor is [batch, freq*2 + channel, time, 2]",
        "axes": ["batch", "freq_x_channel", "time", "complex"],
        "freq_x_channel": "row = freq_bin * 2 + channel (stereo interleaved, frequency-major); channel 0 = left",
        "complex": "last axis = [real, imag] (torch.view_as_real)",
        "time": "STFT frames, center=True, so frames = samples / hop + 1",
        "freq_bins": "n_fft / 2 + 1 (one-sided)",
        "mask": "same layout as the model's mask output: [batch, stems=1, freq_x_channel(band-selected), time, 2] "
        "is scatter-added back to [freq_x_channel, time] and divided by bands-per-bin before the complex multiply",
        "source": "MelBandRoformer.forward in audio_separator/separator/uvr_lib_v5/roformer/mel_band_roformer.py: "
        "rearrange 'b s f t c -> b (f s) t c'",
    },
    "stft": {
        "window": "hann, periodic (torch.hann_window), length = n_fft",
        "win_length": "n_fft",
        "center": True,
        "pad_mode": "reflect",
        "normalized": False,
        "onesided": True,
        "istft": "torch.istft, same window/hop, length=None, so output = hop * (frames - 1) samples",
    },
    "chunking": {
        "chunk_size": "stft_hop_length * (dim_t - 1) with dim_t = inference.dim_t (1101)",
        "step": "chunk_size // num_overlap (num_overlap = inference.num_overlap = 1 in the model yaml)",
        "starts": "0, step, 2*step, ...; the first offset with offset + chunk_size >= length is replaced by "
        "length - chunk_size (tail chunk, overlapping the previous one) and stops the schedule",
        "weights": "scipy.signal.windows.hamming(chunk_size), symmetric (sym=True)",
        "combine": "result += out * w, counter += w; result / max(counter, 1e-10)",
        "input_normalisation": "audio-separator peak-normalises the mix to 0.9 only when its peak exceeds 0.9, "
        "and normalises each output stem the same way; the secondary stem is mix - vocals",
    },
    "gain_network": "g(f,t) = 0.5 + 0.4*sin(0.37*f + 0.11*t); f = model-layout row, t = frame inside the chunk; "
    "applied to real and imaginary parts; STFT -> gain -> iSTFT per chunk",
    "files_note": "raw little-endian float32, row-major, shapes listed per file; signal is [channel, sample]; "
    "stft_model_layout is [freq*2+channel, frame, 2]; istft_gained and chunked_* are [channel, sample]",
}


def real_model_params() -> dict:
    """Geometry of the shipped checkpoint, copied into both params.json files for tasks 03/04."""
    real = SETS[1]
    return {
        "n_fft": real.n_fft,
        "hop": real.hop,
        "win_length": real.n_fft,
        "freq_bins": real.freq_bins,
        "layout_rows": real.freq_bins * CHANNELS,
        "frames_per_chunk": real.dim_t,
        "chunk_size": real.chunk_size,
        "num_overlap": 1,
        "network": "dim 384, depth 6, 60 mel bands, heads 8, dim_head 64, time/freq transformer depth 1",
    }


def main() -> None:
    inst = load_inference_instance()
    sets = {spec.name: build_set(spec, inst) for spec in SETS}
    for spec in SETS:
        params = {**SHARED_PARAMS, "model_real": real_model_params(), "set": spec.name, **sets[spec.name]}
        (spec.out_dir / "params.json").write_text(json.dumps(params, indent=2))
        total = sum(p.stat().st_size for p in spec.out_dir.iterdir())
        print(f"{spec.name}: {spec.out_dir} {total / 1024:.0f} KB; checks {sets[spec.name]['checks']}")


if __name__ == "__main__":
    main()
