"""MDX-Net goldens (L2 #02): STFT layout, chunked overlap-add and the file pipeline with a deterministic gain network.

Committed set (scaled-down parameters, < 300 KB) -> fixtures/golden/mdx/
Model-size set (real UVR-MDX-NET-Voc_FT parameters) -> $RIFF_STEM_SCRATCH/golden/mdx/

All tensors are raw little-endian float32, row-major; shapes are listed in params.json.
The maths is re-implemented here (own STFT calls, own chunk loop, own pipeline) and checked against audio-separator's
own MDXSeparator (stft, stft.inverse, demix, separate_numpy) with the same gain network standing in for the ONNX model
(>= 90 dB SNR), once per parameter set. The model file is only needed to build the MDXSeparator instance and to read
the real parameters; it is downloaded by audio-separator when absent.

    uv run --project tools/reference python tools/reference/goldens_mdx.py
"""

import json
import logging
import os
from dataclasses import dataclass
from pathlib import Path

from paths import REPO, SCRATCH

MODEL_DIR = SCRATCH / "models" / "audio-separator"
MODEL_FILE = "UVR-MDX-NET-Voc_FT.onnx"

# Goldens are CPU-only and must not wake the GPU or the AI stack.
os.environ["CUDA_VISIBLE_DEVICES"] = "-1"
os.environ["TQDM_DISABLE"] = "1"

import numpy as np  # noqa: E402
import onnxruntime as ort  # noqa: E402
import torch  # noqa: E402
from audio_separator.separator import Separator  # noqa: E402

from goldens import CHANNELS, MIN_PARITY_DB, SAMPLE_RATE, gain, synth_signal, write_f32  # noqa: E402
from metrics import snr_db as raw_snr_db  # noqa: E402

ZEROED_BINS = 3  # MDXSeparator.run_model zeroes spek[:, :, :3, :] before the model
PEAK_CEILING = 0.9  # audio-separator normalization_threshold; amplification_threshold is 0.0 (never amplifies)
PIPELINE_PEAK = 1.4  # pipeline input is scaled to this peak so the peak-normalisation quirks show


@dataclass(frozen=True)
class MdxSet:
    name: str
    out_dir: Path
    n_fft: int
    hop: int
    dim_f: int
    dim_t: int  # frames per chunk; chunk samples = hop * (dim_t - 1)
    compensate: float
    signal_len: int
    short_len: int  # shorter than one gen_size: exercises padding and the short last window
    overlaps: tuple[float, ...]

    @property
    def chunk_size(self) -> int:
        return self.hop * (self.dim_t - 1)

    @property
    def trim(self) -> int:
        return self.n_fft // 2

    @property
    def gen_size(self) -> int:
        return self.chunk_size - 2 * self.trim

    @property
    def freq_bins(self) -> int:
        return self.n_fft // 2 + 1


def snr_db(reference: np.ndarray, estimate: np.ndarray) -> float:
    """Capped so bit-identical results stay valid JSON (inf is not)."""
    return min(raw_snr_db(reference, estimate), 300.0)


def synth_pipeline_signal(length: int) -> np.ndarray:
    wave = synth_signal(length)
    return (wave * (PIPELINE_PEAK / np.abs(wave).max())).astype(np.float32)


def gain_planes(dim_f: int, frames: int) -> np.ndarray:
    """(4, dim_f, frames) gain; plane = channel*2 + re/im, row index for g is bin*2 + channel (same g as the Roformer set)."""
    per_row = gain(dim_f * 2, frames).reshape(dim_f, 2, frames)
    return np.stack([per_row[:, 0], per_row[:, 0], per_row[:, 1], per_row[:, 1]])


def stft_planes(chunk: torch.Tensor, spec: MdxSet) -> torch.Tensor:
    """(2, samples) -> (4, dim_f, frames): the model's input layout without the batch axis."""
    complex_spec = torch.stft(
        chunk, n_fft=spec.n_fft, hop_length=spec.hop, win_length=spec.n_fft, window=torch.hann_window(spec.n_fft),
        center=True, return_complex=True,
    )
    channels, bins, frames = complex_spec.shape
    planes = torch.view_as_real(complex_spec).permute(0, 3, 1, 2).reshape(channels * 2, bins, frames)
    return planes[:, : spec.dim_f]


def istft_planes(planes: torch.Tensor, spec: MdxSet) -> torch.Tensor:
    """(4, dim_f, frames) -> (2, hop * (frames - 1)): bins above dim_f come back as zeros."""
    _, dim_f, frames = planes.shape
    full = torch.cat([planes, torch.zeros(4, spec.freq_bins - dim_f, frames)], dim=1).reshape(2, 2, spec.freq_bins, frames)
    return torch.istft(
        torch.complex(full[:, 0], full[:, 1]), n_fft=spec.n_fft, hop_length=spec.hop, win_length=spec.n_fft,
        window=torch.hann_window(spec.n_fft), center=True,
    )


def gain_network(chunk: torch.Tensor, spec: MdxSet) -> torch.Tensor:
    planes = stft_planes(chunk, spec).clone()
    planes[:, :ZEROED_BINS] = 0
    planes = planes * torch.from_numpy(gain_planes(spec.dim_f, planes.shape[2]))
    return istft_planes(planes, spec)


def demix(mix: np.ndarray, spec: MdxSet, overlap: float, network) -> np.ndarray:
    """Port of MDXSeparator.demix (is_match_mix=False): (2, N) -> (2, N)."""
    length = mix.shape[1]
    pad = spec.gen_size + spec.trim - length % spec.gen_size
    mixture = np.concatenate(
        [np.zeros((2, spec.trim), np.float32), mix, np.zeros((2, pad), np.float32)], axis=1
    )
    step = int((1 - overlap) * spec.chunk_size)
    result = np.zeros_like(mixture)
    divider = np.zeros_like(mixture)
    for start in range(0, mixture.shape[1], step):
        end = min(start + spec.chunk_size, mixture.shape[1])
        actual = end - start
        part = np.zeros((2, spec.chunk_size), np.float32)
        part[:, :actual] = mixture[:, start:end]
        out = network(torch.from_numpy(part)).numpy()[:, :actual]
        if overlap != 0:
            window = np.hanning(actual)  # symmetric, length of the (possibly short) last chunk
            out = out * window
            divider[:, start:end] += window
        else:
            divider[:, start:end] += 1
        result[:, start:end] += out
    with np.errstate(divide="ignore", invalid="ignore"):  # 0/0 only inside the trimmed edges
        combined = result / divider
    return combined[:, spec.trim : -spec.trim][:, :length]


def chunk_starts(length: int, spec: MdxSet, overlap: float) -> list[int]:
    pad = spec.gen_size + spec.trim - length % spec.gen_size
    padded = spec.trim + length + pad
    return list(range(0, padded, int((1 - overlap) * spec.chunk_size)))


def normalise(wave: np.ndarray) -> np.ndarray:
    """spec_utils.normalize with max_peak 0.9, min_peak 0.0: scale down only when above the ceiling."""
    peak = np.abs(wave).max()
    return wave * (PEAK_CEILING / peak) if peak > PEAK_CEILING else wave


def pipeline(audio: np.ndarray, spec: MdxSet, overlap: float, network) -> dict[str, np.ndarray]:
    """Port of MDXSeparator.separate (return_numpy, invert_using_spec False). audio (2, N) -> stems (2, N)."""
    peak = np.abs(audio).max()
    mix = normalise(audio)
    vocals = demix(mix, spec, overlap, network) * peak  # scaled by the ORIGINAL peak: audio-separator behaviour
    instrumental = mix - vocals * spec.compensate  # compensate only touches the subtracted vocals
    return {"vocals": normalise(vocals), "instrumental": normalise(instrumental)}


def configure(inst, spec: MdxSet, overlap: float) -> None:
    """Swap only the geometry; demix rebuilds its STFT from these attributes. The ONNX session becomes the gain stub."""
    inst.n_fft, inst.hop_length, inst.dim_f, inst.segment_size, inst.overlap = (
        spec.n_fft, spec.hop, spec.dim_f, spec.dim_t, overlap,
    )
    inst.compensate = spec.compensate

    def stub(spek: torch.Tensor) -> np.ndarray:
        arr = spek.cpu().numpy()
        return arr * gain_planes(spec.dim_f, arr.shape[-1])[None]

    inst.model_run = stub


def build_set(spec: MdxSet, inst) -> dict:
    spec.out_dir.mkdir(parents=True, exist_ok=True)
    wave = synth_signal(spec.signal_len)
    short = synth_signal(spec.short_len)
    files: dict[str, dict] = {
        "signal": write_f32(spec.out_dir / "signal.f32", wave),
        "short_signal": write_f32(spec.out_dir / "short_signal.f32", short),
    }
    checks: dict[str, object] = {}

    # STFT layout and iSTFT of the gained, bin-zeroed spectrum, one chunk, against audio-separator's STFT class.
    configure(inst, spec, spec.overlaps[0])
    inst.initialize_model_settings()
    head = torch.from_numpy(wave[:, : spec.chunk_size])
    planes = stft_planes(head, spec)
    theirs_stft = inst.stft(head[None])[0]
    if tuple(theirs_stft.shape) != (4, spec.dim_f, spec.dim_t):
        raise SystemExit(f"{spec.name}: audio-separator STFT shape {tuple(theirs_stft.shape)}")
    checks["stft_vs_audio_separator_snr_db"] = snr_db(theirs_stft.numpy(), planes.numpy())
    files["stft_mdx_layout"] = write_f32(spec.out_dir / "stft_mdx_layout.f32", planes.numpy())

    gained = gain_network(head, spec)
    theirs_spek = inst.stft(head[None])
    theirs_spek[:, :, :ZEROED_BINS, :] *= 0
    theirs_gained = inst.stft.inverse(torch.from_numpy(inst.model_run(theirs_spek)))[0]
    checks["istft_gained_vs_audio_separator_snr_db"] = snr_db(theirs_gained.numpy(), gained.numpy())
    files["istft_gained"] = write_f32(spec.out_dir / "istft_gained.f32", gained.numpy())

    network = lambda chunk: gain_network(chunk, spec)  # noqa: E731
    chunked: list[np.ndarray] = []
    demix_db: dict[str, float] = {}
    for overlap in spec.overlaps:
        configure(inst, spec, overlap)
        mine = demix(wave, spec, overlap, network)
        db = snr_db(inst.demix(wave.copy()), mine)
        demix_db[f"overlap_{overlap}"] = db
        if db < MIN_PARITY_DB:
            raise SystemExit(f"{spec.name} overlap {overlap}: re-implementation vs audio-separator only {db:.1f} dB")
        name = f"chunked_overlap_{round(overlap * 100):03d}"
        files[name] = write_f32(spec.out_dir / f"{name}.f32", mine)
        chunked.append(mine)
    # Overlaps that schedule the same chunks would hide overlap-add bugs.
    if any(np.array_equal(chunked[0], other) for other in chunked[1:]):
        raise SystemExit(f"{spec.name}: signal too short, overlaps give identical chunk schedules")

    overlap = spec.overlaps[0]
    configure(inst, spec, overlap)
    mine_short = demix(short, spec, overlap, network)
    db = snr_db(inst.demix(short.copy()), mine_short)
    demix_db["short_input"] = db
    if db < MIN_PARITY_DB:
        raise SystemExit(f"{spec.name} short input: re-implementation vs audio-separator only {db:.1f} dB")
    files["short_chunked_overlap_025"] = write_f32(spec.out_dir / "short_chunked_overlap_025.f32", mine_short)
    checks["demix_vs_audio_separator_snr_db"] = demix_db

    # Whole pipeline (peak normalisation, compensate, second stem) on a loud short input via separate_numpy.
    loud = synth_pipeline_signal(spec.short_len)
    mine_stems = pipeline(loud, spec, overlap, network)
    theirs_stems = inst.separate(loud.T.copy(), return_numpy=True)
    pipeline_db: dict[str, float] = {}
    for stem, key in (("vocals", inst.primary_stem_name), ("instrumental", inst.secondary_stem_name)):
        pipeline_db[stem] = snr_db(theirs_stems[key].T, mine_stems[stem])
        if pipeline_db[stem] < MIN_PARITY_DB:
            raise SystemExit(f"{spec.name} pipeline {stem}: only {pipeline_db[stem]:.1f} dB")
        files[f"pipeline_{stem}"] = write_f32(spec.out_dir / f"pipeline_{stem}.f32", mine_stems[stem])
    files["pipeline_in"] = write_f32(spec.out_dir / "pipeline_in.f32", loud)
    checks["pipeline_vs_audio_separator_snr_db"] = pipeline_db

    return {
        "n_fft": spec.n_fft,
        "hop": spec.hop,
        "dim_f": spec.dim_f,
        "dim_t": spec.dim_t,
        "compensate": spec.compensate,
        "chunk_size": spec.chunk_size,
        "trim": spec.trim,
        "gen_size": spec.gen_size,
        "freq_bins": spec.freq_bins,
        "signal_len": spec.signal_len,
        "short_len": spec.short_len,
        "pipeline_input_peak": PIPELINE_PEAK,
        "overlaps": list(spec.overlaps),
        "chunk_starts": {str(o): chunk_starts(spec.signal_len, spec, o) for o in spec.overlaps},
        "short_chunk_starts": chunk_starts(spec.short_len, spec, spec.overlaps[0]),
        "files": files,
        "checks": checks,
    }


def load_inference_instance():
    separator = Separator(log_level=logging.WARNING, model_file_dir=str(MODEL_DIR), use_autocast=False)
    separator.load_model(MODEL_FILE)
    return separator, separator.model_instance


def real_model_params(separator, inst) -> dict:
    session = ort.InferenceSession(inst.model_path, providers=["CPUExecutionProvider"])
    (model_input,), (model_output,) = session.get_inputs(), session.get_outputs()
    return {
        "model_file": MODEL_FILE,
        "model_data": inst.model_data,
        "n_fft": inst.n_fft,
        "hop": inst.hop_length,
        "dim_f": inst.dim_f,
        "dim_t": inst.dim_t,
        "segment_size": inst.segment_size,
        "overlap": inst.overlap,
        "batch_size": inst.batch_size,
        "enable_denoise": bool(inst.enable_denoise),
        "invert_using_spec": bool(inst.invert_using_spec),
        "compensate": inst.compensate,
        "normalization_threshold": separator.normalization_threshold,
        "amplification_threshold": separator.amplification_threshold,
        "primary_stem": inst.primary_stem_name,
        "secondary_stem": inst.secondary_stem_name,
        "onnx_input": {"name": model_input.name, "type": model_input.type, "shape": model_input.shape},
        "onnx_output": {"name": model_output.name, "type": model_output.type, "shape": model_output.shape},
    }


SHARED_PARAMS = {
    "model": "UVR-MDX-NET-Voc_FT.onnx (UVR MDX-Net vocals fine-tune, via audio-separator 0.49.1 MDXSeparator)",
    "sample_rate": SAMPLE_RATE,
    "channels": CHANNELS,
    "spectrogram_layout": {
        "summary": "model tensor is [batch, 4, dim_f, dim_t]",
        "axes": ["batch", "channel_x_complex", "freq", "time"],
        "channel_x_complex": "plane = channel * 2 + part: [L re, L im, R re, R im]; channel 0 = left, part 0 = real, 1 = imag",
        "freq": "bins 0 .. dim_f - 1 of the n_fft / 2 + 1 one-sided bins; the bins above are dropped on the way in and "
        "restored as zeros before the iSTFT",
        "time": "STFT frames, center=True: frames = chunk_size / hop + 1 = dim_t",
        "zeroed_bins": "run_model sets bins 0, 1, 2 (planes[:, :3]) to zero before the model; not undone afterwards",
        "output": "the ONNX output is the estimated vocals spectrogram in the same layout (not a mask); "
        "it goes straight to the iSTFT, no multiply with the input",
        "source": "STFT.__call__ / STFT.inverse in audio_separator/separator/uvr_lib_v5/stft.py, "
        "MDXSeparator.run_model in architectures/mdx_separator.py",
    },
    "stft": {
        "window": "hann, periodic (torch.hann_window), length = n_fft",
        "win_length": "n_fft",
        "center": True,
        "pad_mode": "reflect (torch.stft default)",
        "normalized": False,
        "onesided": True,
        "istft": "torch.istft, same window/hop, center=True, length=None, so output = hop * (frames - 1) samples "
        "= chunk_size; per-batch input is the zero-padded-to-n_fft/2+1 spectrogram",
    },
    "chunking": {
        "chunk_size": "hop * (segment_size - 1), segment_size = dim_t = 2 ** mdx_dim_t_set (the ONNX path needs segment_size == dim_t)",
        "trim": "n_fft // 2",
        "gen_size": "chunk_size - 2 * trim",
        "padding": "pad = gen_size + trim - (N % gen_size) (always >= trim + 1); mixture = [trim zeros | mix | pad zeros]; "
        "no special case for short input",
        "step": "int((1 - overlap) * chunk_size), overlap = 0.25 so 0.75 * chunk_size exactly",
        "starts": "range(0, len(mixture), step); every start is used, including starts whose chunk runs past the end",
        "last_chunk": "end = min(start + chunk_size, len(mixture)); the chunk is zero-padded on the right to chunk_size for "
        "the model; only the first (end - start) output samples are kept",
        "weights": "numpy.hanning(end - start) (symmetric, endpoints 0) when overlap != 0, so the last short chunk gets a "
        "window of its own shorter length; overlap == 0 uses weight 1",
        "combine": "result[start:end] += out * w, divider[start:end] += w; result / divider (no epsilon: 0/0 only in the "
        "trimmed edges)",
        "crop": "result[:, trim:-trim][:, :N]",
        "batching": "each chunk is its own batch of 1; batch_size only splits a one-chunk tensor, so it never changes the result",
    },
    "pipeline": {
        "mix_normalisation": "peak = max(abs(mix)); mix is scaled to 0.9 in place only when peak > 0.9 (never amplified)",
        "primary": "demix(mix) * peak, with peak the ORIGINAL peak (not 0.9): above 0.9 the vocals come out peak / 0.9 too loud",
        "secondary": "mix_normalised - primary * compensate (invert_using_spec False, so the match-mix demix audio-separator "
        "still runs is unused); compensate = 1.021 for Voc_FT applies only here",
        "denoise": "off (enable_denoise False); on would run the model on -spek and +spek and average",
        "stems": "each stem is peak-normalised to 0.9 again when above it; stem order primary = vocals, secondary = instrumental",
        "match_mix_demix": "is_match_mix=True (overlap 0.02, no model) is only needed when invert_using_spec is True; skip it",
    },
    "gain_network": "g(f,t) = 0.5 + 0.4*sin(0.37*f + 0.11*t); f = bin*2 + channel (same value for the re and im plane of a "
    "channel), t = frame inside the chunk; per chunk: STFT -> zero bins 0..2 -> gain -> iSTFT",
    "files_note": "raw little-endian float32, row-major, shapes listed per file; signals and stems are [channel, sample]; "
    "stft_mdx_layout is [4, dim_f, frame] for the first chunk of signal; istft_gained is [2, chunk_size] for that chunk; "
    "chunked_overlap_NNN is demix() output at overlap NNN/100 (no pipeline scaling); short_chunked_overlap_025 is demix() of "
    "short_signal; pipeline_* are the stems for pipeline_in at overlap 0.25",
}


def main() -> None:
    separator, inst = load_inference_instance()
    real = real_model_params(separator, inst)
    sets = (
        MdxSet("scaled", REPO / "fixtures" / "golden" / "mdx", 256, 64, 96, 32, real["compensate"], 4400, 700, (0.25, 0.5)),
        MdxSet(
            "model", SCRATCH / "golden" / "mdx", real["n_fft"], real["hop"], real["dim_f"], real["dim_t"],
            real["compensate"], 700000, 20000, (0.25, 0.5),
        ),
    )
    built = {spec.name: build_set(spec, inst) for spec in sets}
    for spec in sets:
        params = {**SHARED_PARAMS, "model_real": real, "set": spec.name, **built[spec.name]}
        (spec.out_dir / "params.json").write_text(json.dumps(params, indent=2), newline="\n")
        total = sum(p.stat().st_size for p in spec.out_dir.iterdir())
        print(f"{spec.name}: {spec.out_dir} {total / 1024:.0f} KB; checks {built[spec.name]['checks']}")


if __name__ == "__main__":
    main()
