"""Run an MDX-Net reference (audio-separator 0.49.1, ONNX Runtime CPU) on the eval clip.

Writes $RIFF_STEM_SCRATCH/ref/<out>/{vocals,instrumental}.wav, file-pipeline/, timing.json and the model's spectrogram
input/output for chunk 0 as chunk0_spec_in.npy / chunk0_spec_out.npy (L2 #02, D1, D6). Defaults to UVR-MDX-NET-Voc_FT.
--segment-size must be the ONNX graph's frame count, or audio-separator converts the graph to PyTorch instead.

    uv run --project tools/reference python tools/reference/record_mdx.py
    uv run --project tools/reference python tools/reference/record_mdx.py \
        --model kuielab_a_vocals.onnx --segment-size 512 --out mdx-kuielab-a-vocals

--quick separates the clip once through the file path and writes only file-pipeline/ and quick.json, which names each
stem's file, the model's own stem first (used by tools/catalog/verify_mdx.py).
"""

import argparse
import hashlib
import json
import logging
import os
import platform
import statistics
import time
from pathlib import Path

from paths import SCRATCH

MODEL_DIR = SCRATCH / "models" / "audio-separator"
args_parser = argparse.ArgumentParser()
args_parser.add_argument("--model", default="UVR-MDX-NET-Voc_FT.onnx", help="file in scratch/models/audio-separator/")
args_parser.add_argument("--segment-size", type=int, default=256, help="frames per chunk")
args_parser.add_argument("--out", default="mdx-cpu", help="directory under scratch/ref/")
args_parser.add_argument("--quick", action="store_true", help="one file run, no warm runs or chunk dumps")
ARGS = args_parser.parse_args()

MODEL_FILE = ARGS.model
EVAL_DIR = SCRATCH / "eval"
OUT_DIR = SCRATCH / "ref" / ARGS.out
WARM_RUNS = 3

# Must be set before torch/tqdm are imported: the reference is CPU-only and must not wake the GPU.
os.environ["TQDM_DISABLE"] = "1"
os.environ["CUDA_VISIBLE_DEVICES"] = "-1"

import numpy as np  # noqa: E402
import onnxruntime as ort  # noqa: E402
import soundfile as sf  # noqa: E402
import torch  # noqa: E402
from audio_separator.separator import Separator  # noqa: E402
from audio_separator.separator.uvr_lib_v5 import spec_utils  # noqa: E402

from metrics import median_track_sdr, snr_db  # noqa: E402


def timed(fn):
    start = time.perf_counter()
    result = fn()
    return result, time.perf_counter() - start


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def record_chunk0(inst, mix: np.ndarray) -> dict:
    """One untimed demix with model_run wrapped to keep the first call's spectrogram input and output."""
    original = inst.model_run
    saved: list[tuple[np.ndarray, np.ndarray]] = []

    def recording(spek):
        out = original(spek)
        if not saved:
            saved.append((spek.cpu().numpy().copy(), np.array(out)))
        return out

    inst.model_run = recording
    try:
        inst.demix(mix.copy())
    finally:
        inst.model_run = original
    spec_in, spec_out = saved[0]
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    np.save(OUT_DIR / "chunk0_spec_in.npy", spec_in)
    np.save(OUT_DIR / "chunk0_spec_out.npy", spec_out)
    return {"input_shape": list(spec_in.shape), "output_shape": list(spec_out.shape), "chunk_index": 0, "start": 0}


def record_quick(separator: Separator) -> None:
    """One file-path run. quick.json is written last, so its presence means the reference is complete."""
    inst = separator.model_instance
    files = [Path(f).name for f in separator.separate(str(EVAL_DIR / "mix.wav"))]
    stems = {name: next(f for f in files if f"_({name})_" in f) for name in (inst.primary_stem_name, inst.secondary_stem_name)}
    quick = {
        "audio_separator": "0.49.1",
        "model_sha256": sha256(MODEL_DIR / MODEL_FILE),
        "n_fft": inst.n_fft,
        "dim_f": inst.dim_f,
        "dim_t": inst.dim_t,
        "compensate": inst.compensate,
        "stems": stems,
    }
    (OUT_DIR / "quick.json").write_text(json.dumps(quick, indent=2), newline="\n")
    print(json.dumps(quick, indent=2))


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    audio, sample_rate = sf.read(EVAL_DIR / "mix.wav", dtype="float32", always_2d=True)
    if sample_rate != 44100 or audio.shape[1] != 2:
        raise SystemExit(f"eval clip must be 44.1 kHz stereo, got {sample_rate} Hz x {audio.shape[1]}")

    separator = Separator(
        log_level=logging.WARNING,
        model_file_dir=str(MODEL_DIR),
        output_dir=str(OUT_DIR / "file-pipeline"),
        use_autocast=False,
        use_native_fp16=False,
        use_torch_compile=False,
        mdx_params={"hop_length": 1024, "segment_size": ARGS.segment_size, "overlap": 0.25, "batch_size": 1, "enable_denoise": False},
    )
    _, load_s = timed(lambda: separator.load_model(MODEL_FILE))
    inst = separator.model_instance
    if inst.torch_device.type != "cpu":
        raise SystemExit(f"requested cpu but audio-separator selected {inst.torch_device}")
    if inst.onnx_execution_provider != ["CPUExecutionProvider"]:
        raise SystemExit(f"expected the CPU execution provider, got {inst.onnx_execution_provider}")
    if ARGS.quick:
        if inst.uses_pytorch_inference:
            raise SystemExit(f"--segment-size {ARGS.segment_size} is not the model's {inst.dim_t} frames")
        record_quick(separator)
        return

    # What separate() hands to demix: stereo (2, N), peak-normalised to 0.9 when above it.
    mix = inst.prepare_mix(audio)
    peak = float(np.abs(mix).max())
    mix = spec_utils.normalize(wave=mix, max_peak=separator.normalization_threshold, min_peak=separator.amplification_threshold)

    def demix():
        return inst.demix(mix.copy())

    _, cold_demix_s = timed(demix)
    warm = [timed(demix)[1] for _ in range(WARM_RUNS)]
    stems, pipeline_numpy_s = timed(lambda: separator.separate_numpy(audio, sample_rate))
    _, pipeline_file_s = timed(lambda: separator.separate(str(EVAL_DIR / "mix.wav")))

    vocals = stems[inst.primary_stem_name]
    instrumental = stems[inst.secondary_stem_name]
    sf.write(OUT_DIR / "vocals.wav", vocals, 44100, subtype="FLOAT")
    sf.write(OUT_DIR / "instrumental.wav", instrumental, 44100, subtype="FLOAT")

    chunk0 = record_chunk0(inst, mix)

    offsets = json.loads((EVAL_DIR / "offsets.json").read_text())["tracks"]
    truth_voc, _ = sf.read(EVAL_DIR / "vocals.wav", dtype="float32", always_2d=True)
    truth_acc, _ = sf.read(EVAL_DIR / "accompaniment.wav", dtype="float32", always_2d=True)
    sdr_voc, skipped_voc = median_track_sdr(truth_voc, vocals, offsets)
    sdr_acc, skipped_acc = median_track_sdr(truth_acc, instrumental, offsets)

    # The CUDA Roformer reference is a different model: its SNR vs this one is context, not a bar.
    roformer_voc, _ = sf.read(SCRATCH / "ref" / "cpu" / "vocals.wav", dtype="float32", always_2d=True)

    duration_s = audio.shape[0] / 44100
    chunk_size = inst.hop_length * (inst.segment_size - 1)
    step = int((1 - inst.overlap) * chunk_size)
    trim = inst.n_fft // 2
    gen_size = chunk_size - 2 * trim
    padded = trim + audio.shape[0] + gen_size + trim - audio.shape[0] % gen_size
    timing = {
        "device": "cpu",
        "settings": {
            "audio_separator": "0.49.1",
            "model_file": MODEL_FILE,
            "model_sha256": sha256(MODEL_DIR / MODEL_FILE),
            "torch": torch.__version__,
            "onnxruntime": ort.__version__,
            "onnx_execution_provider": inst.onnx_execution_provider,
            "cpu": platform.processor(),
            "cpu_threads": torch.get_num_threads(),
            "use_autocast": separator.use_autocast,
            "batch_size": inst.batch_size,
            "overlap": inst.overlap,
            "enable_denoise": bool(inst.enable_denoise),
            "n_fft": inst.n_fft,
            "hop": inst.hop_length,
            "dim_f": inst.dim_f,
            "dim_t": inst.dim_t,
            "segment_size": inst.segment_size,
            "compensate": inst.compensate,
            "chunk_size": chunk_size,
            "step": step,
            "num_chunks": len(range(0, padded, step)),
            "normalization_threshold": separator.normalization_threshold,
            "amplification_threshold": separator.amplification_threshold,
            "clip_seconds": duration_s,
            "clip_peak": peak,
        },
        "timing_s": {
            "model_load": load_s,
            "demix_cold_first_call": cold_demix_s,
            "cold_total_load_plus_first_demix": load_s + cold_demix_s,
            "demix_warm_runs": warm,
            "demix_warm_median": statistics.median(warm),
            "pipeline_in_memory_warm": pipeline_numpy_s,
            "pipeline_file_warm": pipeline_file_s,
        },
        "realtime_factor_warm_demix": duration_s / statistics.median(warm),
        "quality_vs_musdb_truth": {
            "vocals_median_sdr_db": sdr_voc,
            "vocals_tracks_skipped": skipped_voc,
            "instrumental_median_sdr_db": sdr_acc,
            "instrumental_tracks_skipped": skipped_acc,
        },
        "vocals_snr_db_vs_roformer_cpu_reference": snr_db(roformer_voc, vocals),
        "chunk0": chunk0,
    }
    (OUT_DIR / "timing.json").write_text(json.dumps(timing, indent=2), newline="\n")
    print(json.dumps({**timing["timing_s"], "sdr": timing["quality_vs_musdb_truth"], "num_chunks": timing["settings"]["num_chunks"]}, indent=2))


if __name__ == "__main__":
    main()
