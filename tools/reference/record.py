"""Run the PyTorch Mel-Band Roformer reference (audio-separator 0.49.1) on the eval clip.

Writes scratch/ref/<device>/{vocals,instrumental}.wav + timing.json and, for chunks 0, 1 and
the last, the model's waveform input/output as .npy in scratch/ref/chunks/ (D4, D6).

    uv run --project tools/reference python tools/reference/record.py --device cpu
    bash scripts/gpu.sh uv run --project tools/reference python tools/reference/record.py --device cuda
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

REPO = Path(__file__).resolve().parents[2]
SCRATCH = REPO / "scratch"
MODEL_DIR = SCRATCH / "models" / "audio-separator"
MODEL_FILE = "vocals_mel_band_roformer.ckpt"
EVAL_DIR = SCRATCH / "eval"
WARM_RUNS = 3

args_parser = argparse.ArgumentParser()
args_parser.add_argument("--device", choices=["cuda", "cpu"], required=True)
ARGS = args_parser.parse_args()

# Both must be set before torch/tqdm are imported.
os.environ["TQDM_DISABLE"] = "1"
if ARGS.device == "cpu":
    os.environ["CUDA_VISIBLE_DEVICES"] = "-1"

import numpy as np  # noqa: E402
import soundfile as sf  # noqa: E402
import torch  # noqa: E402
from audio_separator.separator import Separator  # noqa: E402
from audio_separator.separator.uvr_lib_v5 import spec_utils  # noqa: E402

from metrics import median_track_sdr, snr_db  # noqa: E402

# D4: fp32 gate runs with TF32 explicitly off.
torch.backends.cuda.matmul.allow_tf32 = False
torch.backends.cudnn.allow_tf32 = False
torch.set_float32_matmul_precision("highest")


def sync() -> None:
    if ARGS.device == "cuda":
        torch.cuda.synchronize()


def timed(fn):
    sync()
    start = time.perf_counter()
    result = fn()
    sync()
    return result, time.perf_counter() - start


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def record_chunks(inst, mix: np.ndarray, starts: list[int], chunk_size: int, out_dir: Path) -> dict:
    """One untimed demix with a forward hook that saves the model's waveform I/O for chunks 0, 1, last."""
    wanted = sorted({0, 1, len(starts) - 1})
    state = {"call": 0}
    saved = {}

    def hook(_module, inputs, output):
        idx = state["call"]
        state["call"] += 1
        if idx in wanted:
            saved[idx] = (inputs[0][0].detach().cpu().numpy(), output[0].detach().cpu().numpy())

    handle = inst.model_run.register_forward_hook(hook)
    try:
        inst.demix(mix.copy(), override_model_segment_size=False)
    finally:
        handle.remove()

    out_dir.mkdir(parents=True, exist_ok=True)
    for idx, (chunk_in, chunk_out) in saved.items():
        in_path = out_dir / f"chunk{idx}_in.npy"
        if in_path.exists():
            if not np.array_equal(np.load(in_path), chunk_in):
                raise SystemExit(f"{in_path} differs between runs: inputs must be identical")
        else:
            np.save(in_path, chunk_in)
        np.save(out_dir / f"chunk{idx}_out_{ARGS.device}.npy", chunk_out)
    info = {
        "indices": wanted,
        "starts": {str(i): starts[i] for i in wanted},
        "chunk_size": chunk_size,
        "num_chunks": len(starts),
        "input_shape": list(saved[wanted[0]][0].shape),
        "output_shape": list(saved[wanted[0]][1].shape),
    }
    (out_dir / "chunks.json").write_text(json.dumps(info, indent=2))
    return info


def main() -> None:
    out_dir = SCRATCH / "ref" / ARGS.device
    out_dir.mkdir(parents=True, exist_ok=True)

    audio, sample_rate = sf.read(EVAL_DIR / "mix.wav", dtype="float32", always_2d=True)
    if sample_rate != 44100 or audio.shape[1] != 2:
        raise SystemExit(f"eval clip must be 44.1 kHz stereo, got {sample_rate} Hz x {audio.shape[1]}")

    separator = Separator(
        log_level=logging.WARNING,
        model_file_dir=str(MODEL_DIR),
        output_dir=str(out_dir / "file-pipeline"),
        use_autocast=False,
        use_native_fp16=False,
        use_torch_compile=False,
    )
    _, load_s = timed(lambda: separator.load_model(MODEL_FILE))
    inst = separator.model_instance
    if inst.torch_device.type != ARGS.device:
        raise SystemExit(f"requested {ARGS.device} but audio-separator selected {inst.torch_device}")
    if separator.effective_precision != "fp32" and str(separator.effective_precision) != "float32":
        print(f"note: effective_precision = {separator.effective_precision}")

    cfg = inst.model_data_cfgdict
    chunk_size = int(cfg.model.stft_hop_length) * (int(cfg.inference.dim_t) - 1)
    step = chunk_size // inst.overlap

    # What separate() hands to demix: stereo (2, N), peak-normalised to 0.9.
    mix = inst.prepare_mix(audio)
    mix = spec_utils.normalize(wave=mix, max_peak=separator.normalization_threshold, min_peak=separator.amplification_threshold)
    override = inst._use_model_segment_override(mix.shape[1] / 44100)
    starts = inst._roformer_chunk_starts(mix.shape[1], chunk_size, step)

    def demix():
        return inst.demix(mix.copy(), override_model_segment_size=override)

    _, cold_demix_s = timed(demix)
    warm = [timed(demix)[1] for _ in range(WARM_RUNS)]
    stems, pipeline_numpy_s = timed(lambda: separator.separate_numpy(audio, sample_rate))
    _, pipeline_file_s = timed(lambda: separator.separate(str(EVAL_DIR / "mix.wav")))

    vocals = stems[inst.primary_stem_name]
    instrumental = stems[inst.secondary_stem_name]
    sf.write(out_dir / "vocals.wav", vocals, 44100, subtype="FLOAT")
    sf.write(out_dir / "instrumental.wav", instrumental, 44100, subtype="FLOAT")

    chunks = record_chunks(inst, mix, starts, chunk_size, SCRATCH / "ref" / "chunks")

    offsets = json.loads((EVAL_DIR / "offsets.json").read_text())["tracks"]
    truth_voc, _ = sf.read(EVAL_DIR / "vocals.wav", dtype="float32", always_2d=True)
    truth_acc, _ = sf.read(EVAL_DIR / "accompaniment.wav", dtype="float32", always_2d=True)
    sdr_voc, skipped_voc = median_track_sdr(truth_voc, vocals, offsets)
    sdr_acc, skipped_acc = median_track_sdr(truth_acc, instrumental, offsets)

    duration_s = audio.shape[0] / 44100
    timing = {
        "device": ARGS.device,
        "settings": {
            "audio_separator": "0.49.1",
            "model_file": MODEL_FILE,
            "model_sha256": sha256(MODEL_DIR / MODEL_FILE),
            "torch": torch.__version__,
            "torch_cuda": torch.version.cuda,
            "gpu": torch.cuda.get_device_name(0) if ARGS.device == "cuda" else None,
            "cpu": platform.processor(),
            "cpu_threads": torch.get_num_threads(),
            "tf32_matmul": torch.backends.cuda.matmul.allow_tf32,
            "tf32_cudnn": torch.backends.cudnn.allow_tf32,
            "use_autocast": separator.use_autocast,
            "effective_precision": str(separator.effective_precision),
            "torch_compile": separator.use_torch_compile,
            "batch_size": inst.batch_size,
            "batch_size_note": "Roformer path in 0.49.1 runs one chunk per forward call and ignores batch_size",
            "num_overlap": inst.overlap,
            "chunk_size": chunk_size,
            "step": step,
            "dim_t": int(cfg.inference.dim_t),
            "override_model_segment_size": override,
            "num_chunks": len(starts),
            "normalization_threshold": separator.normalization_threshold,
            "amplification_threshold": separator.amplification_threshold,
            "clip_seconds": duration_s,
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
        "chunks": chunks,
    }
    (out_dir / "timing.json").write_text(json.dumps(timing, indent=2))

    other = "cpu" if ARGS.device == "cuda" else "cuda"
    other_voc = SCRATCH / "ref" / other / "vocals.wav"
    if other_voc.exists():
        cuda_voc, _ = sf.read(SCRATCH / "ref" / "cuda" / "vocals.wav", dtype="float32", always_2d=True)
        cpu_voc, _ = sf.read(SCRATCH / "ref" / "cpu" / "vocals.wav", dtype="float32", always_2d=True)
        cpu_ins, _ = sf.read(SCRATCH / "ref" / "cpu" / "instrumental.wav", dtype="float32", always_2d=True)
        cuda_ins, _ = sf.read(SCRATCH / "ref" / "cuda" / "instrumental.wav", dtype="float32", always_2d=True)
        cross = {
            "vocals_snr_db_cpu_ref_vs_cuda": snr_db(cpu_voc, cuda_voc),
            "instrumental_snr_db_cpu_ref_vs_cuda": snr_db(cpu_ins, cuda_ins),
        }
        (SCRATCH / "ref" / "cuda_vs_cpu.json").write_text(json.dumps(cross, indent=2))
        print(json.dumps(cross))
    print(json.dumps({"device": ARGS.device, **timing["timing_s"], "sdr": timing["quality_vs_musdb_truth"]}, indent=2))


if __name__ == "__main__":
    main()
