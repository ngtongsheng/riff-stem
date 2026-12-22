"""Convert VR models with the shipped converter and compare ONNX Runtime with PyTorch on the CPU.

Reads the checkpoints from `<scratch>/models/uvr`, checks each against the registry's sha256 before loading, and
writes the ONNX files to `<scratch>/ref/vr-onnx`. Every window and batch size must reach the SNR bar, which also
proves that both axes are dynamic.
"""

import argparse
import hashlib
import os
import subprocess
import sys
import tomllib
from pathlib import Path

import numpy as np
import onnxruntime as ort
import torch

from paths import REPO, SCRATCH

RUNTIME = REPO / "crates" / "riff-stem-runtime"
CONVERTER = RUNTIME / "converter" / "convert.py"
CHECKPOINTS = SCRATCH / "models" / "uvr"
OUT_DIR = SCRATCH / "ref" / "vr-onnx"

# A v5 network, a small v5.1 network and a v5.1 network sized by its arch size alone.
MODELS = ("6_HP-Karaoke-UVR", "UVR-DeNoise-Lite", "UVR-DeEcho-DeReverb")
WINDOWS = (320, 512, 1024)
BATCHES = (1, 3)
SNR_BAR_DB = 80.0
SEED = 20261223

sys.path.insert(0, str(CONVERTER.parent))
from convert import load_network  # noqa: E402


def registry_models() -> dict[str, dict]:
    layouts = tomllib.loads((RUNTIME / "registry" / "vr-layouts.toml").read_text(encoding="utf-8"))
    bins = {layout["name"]: layout["bins"] for layout in layouts["layout"]}
    manifest = tomllib.loads((RUNTIME / "registry" / "uvr-models.toml").read_text(encoding="utf-8"))
    return {
        model["id"]: {
            **model["files"]["fp32"],
            "bins": bins[model["chunk"]["layout"]],
            "arch_size": model["chunk"]["arch_size"],
            "nout": model["chunk"].get("nout"),
            "nout_lstm": model["chunk"].get("nout_lstm"),
        }
        for model in manifest["model"]
        if model["arch"] == "vr"
    }


def verified_checkpoint(model: dict) -> Path:
    path = CHECKPOINTS / model["file"]
    with path.open("rb") as file:
        got = hashlib.file_digest(file, "sha256").hexdigest()
    if got != model["sha256"]:
        raise SystemExit(f"{path}: sha256 {got}, the registry pins {model['sha256']}")
    return path


def convert(source: Path, target: Path, model: dict) -> None:
    sizes = {"--bins": model["bins"], "--arch-size": model["arch_size"]}
    sizes |= {"--nout": model["nout"], "--nout-lstm": model["nout_lstm"]}
    args = [text for flag, value in sizes.items() if value is not None for text in (flag, str(value))]
    # This script's own environment must not leak into the converter's.
    env = {k: v for k, v in os.environ.items() if k not in ("PYTHONPATH", "PYTHONHOME", "VIRTUAL_ENV")}
    subprocess.run(
        ["uv", "run", "--locked", "--managed-python", "--script", CONVERTER, "--source", source, "--target", target, *args],
        check=True,
        env=env,
    )


def snr_db(reference: np.ndarray, got: np.ndarray) -> float:
    noise = np.sum((reference.astype(np.float64) - got) ** 2)
    return float(10 * np.log10(np.sum(reference.astype(np.float64) ** 2) / max(noise, 1e-30)))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("models", nargs="*", default=MODELS, help="registry ids of VR models")
    ids = parser.parse_args().models

    registry = registry_models()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(SEED)
    failed = []
    for model_id in ids:
        model = registry[model_id]
        source = verified_checkpoint(model)
        target = OUT_DIR / f"{model_id}.onnx"
        convert(source, target, model)
        network = load_network(source, model["bins"], model["arch_size"], model["nout"], model["nout_lstm"])
        session = ort.InferenceSession(target, providers=["CPUExecutionProvider"])
        for window in WINDOWS:
            for batch in BATCHES:
                magnitudes = rng.random((batch, 2, model["bins"] + 1, window), dtype=np.float32)
                with torch.inference_mode():
                    reference = network(torch.from_numpy(magnitudes)).numpy()
                (mask,) = session.run(None, {session.get_inputs()[0].name: magnitudes})
                if mask.shape != reference.shape:
                    raise SystemExit(f"{model_id}: ONNX mask is {mask.shape}, PyTorch's is {reference.shape}")
                snr = snr_db(reference, mask)
                print(f"{model_id} window {window} batch {batch}: {snr:.1f} dB, mask {mask.shape}", flush=True)
                if snr < SNR_BAR_DB:
                    failed.append(f"{model_id} window {window} batch {batch}")
    if failed:
        raise SystemExit(f"below {SNR_BAR_DB:.0f} dB: {', '.join(failed)}")
    print(f"all masks within {SNR_BAR_DB:.0f} dB")


if __name__ == "__main__":
    main()
