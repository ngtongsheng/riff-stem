"""Run a VR Architecture reference (audio-separator 0.49.1, PyTorch CPU) on the eval clip through the file path.

Reads the checkpoint from $RIFF_STEM_SCRATCH/models/uvr, checks it against the registry's sha256 before it is loaded,
and writes $RIFF_STEM_SCRATCH/ref/<out>/file-pipeline/ (16-bit WAV) and quick.json, which names each stem's file, the
model's own stem first. All band resampling is forced to polyphase, as audio-separator does on Apple silicon (L9 D7).

    uv run --project tools/reference python tools/reference/record_vr.py --model 6_HP-Karaoke-UVR
    uv run --project tools/reference python tools/reference/record_vr.py --model 6_HP-Karaoke-UVR --tta \
        --out uvr-6_HP-Karaoke-UVR-tta
"""

import argparse
import hashlib
import json
import logging
import os
import tomllib
from pathlib import Path

from paths import REPO, SCRATCH

CHECKPOINTS = SCRATCH / "models" / "uvr"
MODEL_DIR = SCRATCH / "models" / "audio-separator"
REGISTRY = REPO / "crates" / "riff-stem-runtime" / "registry" / "uvr-models.toml"
RES_TYPE = "polyphase"

args_parser = argparse.ArgumentParser()
args_parser.add_argument("--model", required=True, help="registry id of a VR model")
args_parser.add_argument("--window", type=int, default=320, choices=(320, 512, 1024))
args_parser.add_argument("--aggression", type=int, default=5)
args_parser.add_argument("--tta", action="store_true")
args_parser.add_argument("--post-process", action="store_true")
args_parser.add_argument("--out", help="directory under scratch/ref/, default uvr-<model>")
ARGS = args_parser.parse_args()

OUT_DIR = SCRATCH / "ref" / (ARGS.out or f"uvr-{ARGS.model}")

# Must be set before torch/tqdm are imported: the reference is CPU-only and must not wake the GPU.
os.environ["TQDM_DISABLE"] = "1"
os.environ["CUDA_VISIBLE_DEVICES"] = "-1"

from audio_separator.separator import Separator  # noqa: E402
from audio_separator.separator.uvr_lib_v5 import spec_utils  # noqa: E402


def verified_checkpoint() -> tuple[str, str]:
    """The model's file name and sha256, once the file matches the registry and is in audio-separator's model folder."""
    manifest = tomllib.loads(REGISTRY.read_text(encoding="utf-8"))
    model = next((m for m in manifest["model"] if m["id"] == ARGS.model and m["arch"] == "vr"), None)
    if model is None:
        raise SystemExit(f"{ARGS.model} is not a VR model in {REGISTRY}")
    pinned = model["files"]["fp32"]
    target = MODEL_DIR / pinned["file"]
    if not target.exists():
        MODEL_DIR.mkdir(parents=True, exist_ok=True)
        target.hardlink_to(CHECKPOINTS / pinned["file"])
    with target.open("rb") as file:
        got = hashlib.file_digest(file, "sha256").hexdigest()
    if got != pinned["sha256"]:
        raise SystemExit(f"{target}: sha256 {got}, the registry pins {pinned['sha256']}")
    return pinned["file"], got


def main() -> None:
    model_file, sha256 = verified_checkpoint()
    settings = {
        "window_size": ARGS.window,
        "aggression": ARGS.aggression,
        "enable_tta": ARGS.tta,
        "enable_post_process": ARGS.post_process,
        "post_process_threshold": 0.2,
        "high_end_process": False,
        "batch_size": 1,
    }
    separator = Separator(
        log_level=logging.WARNING,
        model_file_dir=str(MODEL_DIR),
        output_dir=str(OUT_DIR / "file-pipeline"),
        use_autocast=False,
        use_native_fp16=False,
        use_torch_compile=False,
        vr_params=settings,
    )
    separator.load_model(model_file)
    inst = separator.model_instance
    if inst.torch_device.type != "cpu":
        raise SystemExit(f"requested cpu but audio-separator selected {inst.torch_device}")
    spec_utils.wav_resolution = RES_TYPE
    for band in inst.model_params.param["band"].values():
        band["res_type"] = RES_TYPE

    files = [Path(f).name for f in separator.separate(str(SCRATCH / "eval" / "mix.wav"))]
    stems = {name: next(f for f in files if f"_({name})_" in f) for name in (inst.primary_stem_name, inst.secondary_stem_name)}
    quick = {
        "audio_separator": "0.49.1",
        "model_sha256": sha256,
        "res_type": RES_TYPE,
        "v5_1": inst.is_vr_51_model,
        **settings,
        "stems": stems,
    }
    # Written last, so its presence means the reference is complete.
    (OUT_DIR / "quick.json").write_text(json.dumps(quick, indent=2), newline="\n")
    print(json.dumps(quick, indent=2))


if __name__ == "__main__":
    main()
