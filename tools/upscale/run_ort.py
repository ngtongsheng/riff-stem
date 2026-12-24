# /// script
# requires-python = "==3.12.*"
# dependencies = [
#     "numpy",
#     "onnxruntime-gpu[cuda,cudnn]==1.32.0",
#     "soundfile",
# ]
# ///
"""Apollo's ONNX file in ONNX Runtime on CUDA. Own environment (D13): torch brings CUDA 12, this needs CUDA 13.

    parity   the error gate (D10): largest sample difference from PyTorch's restored/<codec>/NN.npy; writes parity.json
"""

import argparse
import hashlib
import json
import math
import platform
import tempfile
from pathlib import Path

import numpy as np
import onnxruntime as ort

from clips import read
from paths import CLIPS, CLIPS_JSON, ONNX_FP32, RESTORED, UPSCALE
from spectra import RATE, istft, stft

N_FFT = 882
HOP = 441
CUDA = "CUDAExecutionProvider"
CUDA_OPTIONS = {"use_tf32": "0", "arena_extend_strategy": "kSameAsRequested"}
MAX_ERROR = 1e-3
PARITY_JSON = UPSCALE / "parity.json"


def cpu_tensor_work(profile: Path) -> list[str]:
    """Nodes ONNX Runtime ran on the CPU beyond shape operations: they made a float output of more than one element.

    Single floats are the attention scale, 1 / sqrt(head size), which upstream's attention computes from a shape.
    """
    events = [event for event in json.loads(profile.read_text(encoding="utf-8")) if event.get("cat") == "Node"]
    kernels = [event for event in events if "provider" in event.get("args", {})]
    if not any(event["args"]["provider"] == CUDA for event in kernels):
        raise SystemExit(f"no node ran on {CUDA}")
    on_cpu = [event for event in kernels if event["args"]["provider"] != CUDA]
    print(f"profile: {len(kernels) - len(on_cpu)} nodes on CUDA, {len(on_cpu)} on the CPU")
    return [
        event["name"]
        for event in on_cpu
        for output in event["args"]["output_type_shape"]
        for kind, shape in output.items()
        if "float" in kind and math.prod(shape) > 1
    ]


def load_session(model: Path, warm_up: np.ndarray) -> ort.InferenceSession:
    """A CUDA session, proven by a profile of one run on `warm_up` (a spectrum)."""
    ort.preload_dlls()
    with tempfile.TemporaryDirectory() as folder:
        options = ort.SessionOptions()
        options.log_severity_level = 3  # the profile replaces the warnings about shape nodes on the CPU
        options.enable_profiling = True
        options.profile_file_prefix = str(Path(folder) / "ort")
        session = ort.InferenceSession(str(model), options, providers=[(CUDA, CUDA_OPTIONS)])
        if session.get_providers()[0] != CUDA:
            raise SystemExit(f"session runs on {session.get_providers()}, not {CUDA}")
        session.run(None, {"spec": warm_up})
        on_cpu = cpu_tensor_work(Path(session.end_profiling()))
    if on_cpu:
        raise SystemExit("tensor work fell back to the CPU: " + ", ".join(on_cpu[:10]))
    return session


def to_spec(audio: np.ndarray) -> np.ndarray:
    spectrum = stft(audio, N_FFT, HOP)
    return np.stack([spectrum.real, spectrum.imag], axis=-1).astype(np.float32)


def infer(session: ort.InferenceSession, audio: np.ndarray) -> np.ndarray:
    restored = session.run(None, {"spec": to_spec(audio)})[0]
    return istft(restored[..., 0] + 1j * restored[..., 1], N_FFT, HOP, audio.shape[-1])


def restore(session: ort.InferenceSession, audio: np.ndarray, chunk_s: int, overlap_s: int, pad_s: int) -> np.ndarray:
    """(channels, samples) float32 in and out: the chunks of the product setting (D8), one at a time.

    Each chunk is inferred with real audio around it, which is cut off again. At the file's end the window moves left
    instead of running over. Neighbouring chunks cross-fade linearly.
    """
    total = audio.shape[-1]
    chunk, overlap, pad = chunk_s * RATE, overlap_s * RATE, pad_s * RATE
    if total <= chunk:
        return infer(session, audio).astype(np.float32)
    window = chunk + 2 * pad
    starts = [0]
    while starts[-1] + chunk < total:
        starts.append(starts[-1] + chunk - overlap)
    summed = np.zeros(audio.shape)
    weights = np.zeros(total)
    for start in starts:
        end = min(start + chunk, total)
        left = max(0, (total - window) if end == total else (start - pad))
        piece = audio[:, left : left + window]
        piece = np.pad(piece, ((0, 0), (0, window - piece.shape[-1])))
        weight = np.ones(end - start)
        fade = min(overlap, end - start)
        if fade and start > 0:
            weight[:fade] = np.linspace(0, 1, fade)
        if fade and end < total:
            weight[-fade:] = np.linspace(1, 0, fade)
        summed[:, start:end] += infer(session, piece)[:, start - left : end - left] * weight
        weights[start:end] += weight
    return (summed / weights).astype(np.float32)


def compare(reference: np.ndarray, estimate: np.ndarray) -> dict[str, float]:
    if reference.shape != estimate.shape:
        raise ValueError(f"reference is {reference.shape}, estimate {estimate.shape}")
    reference = reference.astype(np.float64)
    error = estimate - reference
    if not np.isfinite(error).all():
        raise ValueError("NaN or infinite samples")
    power = np.mean(error**2)
    return {
        "max_error": float(np.abs(error).max()),
        "rms_error": float(np.sqrt(power)),
        "snr_db": float(10 * np.log10(np.mean(reference**2) / max(power, 1e-30))),
    }


def parity() -> None:
    clips = [clip["id"] for clip in json.loads(CLIPS_JSON.read_text(encoding="utf-8"))["clips"]]
    codecs = [
        codec
        for codec, score in json.loads((UPSCALE / "lsd.json").read_text(encoding="utf-8"))["codecs"].items()
        if score["gate"] == "pass"
    ]
    if not codecs:
        raise SystemExit("no codec passed the LSD gate")
    reference = json.loads((RESTORED / "restore.json").read_text(encoding="utf-8"))
    if reference["device"] != "cuda":
        raise SystemExit("restored/ was not made on CUDA: run restore.py --device cuda")
    setting = {key: reference[key] for key in ("chunk_s", "overlap_s", "pad_s")}

    first = read(CLIPS / f"{clips[0]}.{codecs[0]}.wav")
    session = load_session(ONNX_FP32, to_spec(first[:, : (setting["chunk_s"] + 2 * setting["pad_s"]) * RATE]))
    results = {}
    for codec in codecs:
        results[codec] = {}
        for clip in clips:
            restored = restore(session, read(CLIPS / f"{clip}.{codec}.wav"), **setting)
            row = compare(np.load(RESTORED / codec / f"{clip}.npy"), restored)
            results[codec][clip] = row
            print(f"{codec} {clip}  max {row['max_error']:.2e}  rms {row['rms_error']:.2e}  {row['snr_db']:.1f} dB", flush=True)

    codec_max = {codec: max(row["max_error"] for row in rows.values()) for codec, rows in results.items()}
    overall = max(codec_max.values())
    gate = "pass" if overall <= MAX_ERROR else "fail"
    content = ONNX_FP32.read_bytes()
    record = {
        "gate": gate,
        "limit": MAX_ERROR,
        "max_error": overall,
        "codec_max_error": codec_max,
        "onnx": {"file": ONNX_FP32.name, "bytes": len(content), "sha256": hashlib.sha256(content).hexdigest()},
        "setting": {
            **setting,
            "provider": CUDA,
            "provider_options": CUDA_OPTIONS,
            "onnxruntime": ort.__version__,
            "numpy": np.__version__,
            "python": platform.python_version(),
        },
        "reference": reference,
        "clips": results,
    }
    PARITY_JSON.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8", newline="\n")
    for codec, error in codec_max.items():
        print(f"{codec}: max error {error:.2e} over {len(clips)} clips")
    print(f"error gate: {gate} ({overall:.2e}, limit {MAX_ERROR:.0e})")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("parity", help="compare with PyTorch's output on every clip of the passed codecs")
    parser.parse_args()
    parity()


if __name__ == "__main__":
    main()
