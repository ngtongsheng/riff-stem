"""What verify_mdx.py and verify_vr.py share: running riff-stem on CUDA, its VRAM, its SNR against the audio-separator
reference, and resumable steps over the registry's models."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import soundfile as sf

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "reference"))
from metrics import snr_db  # noqa: E402
from paths import SCRATCH  # noqa: E402

REGISTRY = REPO / "crates" / "riff-stem-runtime" / "registry" / "uvr-models.toml"
RIFF_STEM = REPO / "target" / "release" / ("riff-stem.exe" if os.name == "nt" else "riff-stem")
UVR_MODELS = SCRATCH / "models" / "uvr"
MIX = SCRATCH / "eval" / "mix.wav"
# A VRAM figure counts only if idle use moved less than this over the run: desktop apps share the GPU.
MAX_IDLE_DRIFT_MIB = 32
VRAM_ATTEMPTS = 6
# audio-separator drops a VR model's last partial hop, or adds a sample when it resamples; riff-stem keeps the input's length.
MAX_LENGTH_GAP = 1024


@dataclass(frozen=True)
class Step:
    """One pass over the models: `run` returns what to print, `done` says whether a model can be skipped."""

    run: Callable[[dict], object]
    done: Callable[[dict], bool]


class Results:
    """The committed results, one row per model id in registry order."""

    def __init__(self, path: Path) -> None:
        self.path = path
        self.rows: dict[str, dict] = json.loads(path.read_text()) if path.exists() else {}

    def has(self, model: dict) -> bool:
        return model["id"] in self.rows

    def record(self, model: dict) -> dict:
        self.rows[model["id"]] = row = compare(model)
        ordered = {m["id"]: self.rows[m["id"]] for m in registry_models(model["arch"]) if m["id"] in self.rows}
        self.path.write_text(json.dumps(ordered, indent=2) + "\n", newline="\n")
        return row


def registry_models(arch: str) -> list[dict]:
    models = tomllib.loads(REGISTRY.read_text(encoding="utf-8"))["model"]
    return [m for m in models if m["arch"] == arch]


def plant(source: Path, target: Path) -> None:
    """Hard-links a model file (copies across volumes) unless one of the same size is there."""
    if target.exists() and target.stat().st_size == source.stat().st_size:
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    target.unlink(missing_ok=True)
    try:
        target.hardlink_to(source)
    except OSError:
        shutil.copyfile(source, target)


def cache_dir(model: dict) -> Path:
    return Path(os.environ["RIFF_STEM_CACHE"]) / "models" / model["id"]


def plant_in_cache(model: dict) -> None:
    file = model["files"]["fp32"]["file"]
    plant(UVR_MODELS / file, cache_dir(model) / file)


def reference_dir(model: dict) -> Path:
    return SCRATCH / "ref" / f"uvr-{model['id']}"


def has_reference(model: dict) -> bool:
    return (reference_dir(model) / "quick.json").exists()


def vram_used_mib() -> int:
    query = ["nvidia-smi", "--query-gpu=memory.used", "--format=csv,noheader,nounits", "-i", "0"]
    return int(subprocess.run(query, check=True, capture_output=True, text=True).stdout)


class VramPeak:
    """Peak whole-GPU memory above idle while the block runs (`peak_mib`), and how far idle moved (`drift_mib`)."""

    def __enter__(self) -> "VramPeak":
        self.idle = self.peak = vram_used_mib()
        self.done = threading.Event()
        self.thread = threading.Thread(target=self.sample)
        self.thread.start()
        return self

    def sample(self) -> None:
        while not self.done.wait(0.05):
            self.peak = max(self.peak, vram_used_mib())

    def __exit__(self, *_: object) -> None:
        self.done.set()
        self.thread.join()
        time.sleep(1)  # the process's memory is released a moment after it exits
        self.peak_mib = self.peak - self.idle
        self.drift_mib = abs(vram_used_mib() - self.idle)


def separate_on_cuda(model: dict, out: Path, *flags: str) -> tuple[int, float]:
    """Separates the eval clip into `out`: peak VRAM in MiB and the seconds the whole command took."""
    command = [str(RIFF_STEM), "separate", str(MIX), "--model", model["id"], "--out", str(out), "--json", "--force"]
    command += ["--device", "cuda", "--precision", "fp32", *flags]
    for _ in range(VRAM_ATTEMPTS):
        with VramPeak() as vram:
            started = time.perf_counter()
            subprocess.run(command, check=True, capture_output=True, text=True)
            seconds = time.perf_counter() - started
        if vram.drift_mib < MAX_IDLE_DRIFT_MIB:
            return vram.peak_mib, seconds
    raise ValueError(f"idle VRAM never held still over {VRAM_ATTEMPTS} runs")


def stem_snr_db(model: dict, out: Path) -> dict[str, float]:
    """SNR of each stem in `out` against the reference."""
    reference = json.loads((reference_dir(model) / "quick.json").read_text())
    if reference["model_sha256"] != model["files"]["fp32"]["sha256"]:
        raise ValueError("the reference was recorded with another model file")
    snr = {}
    # Both list the network's own stem first.
    for stem, reference_file in zip(model["stems"], reference["stems"].values(), strict=True):
        want, _ = sf.read(reference_dir(model) / "file-pipeline" / reference_file, dtype="float32", always_2d=True)
        got, _ = sf.read(out / f"mix.{stem}.wav", dtype="float32", always_2d=True)
        gap = len(got) - len(want)
        if abs(gap) >= MAX_LENGTH_GAP:
            raise ValueError(f"{stem}: lengths differ by {gap} samples")
        want = np.pad(want, ((0, max(gap, 0)), (0, 0)))[: len(got)]
        snr[stem] = round(snr_db(want, got), 2)
    return snr


def compare(model: dict) -> dict:
    with tempfile.TemporaryDirectory() as out:
        # A 1 MiB memory budget plans batch 1.
        vram_mib, _ = separate_on_cuda(model, Path(out), "--max-memory", "1")
        snr = stem_snr_db(model, Path(out))
    return {"sha256": model["files"]["fp32"]["sha256"], "snr_db": snr, "vram_per_chunk_mib": vram_mib}


def run_step(description: str | None, arch: str, steps: dict[str, Step]) -> None:
    """Runs the step named on the command line over every model of `arch`; a failed model does not stop the others."""
    parser = argparse.ArgumentParser(description=description, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("step", choices=list(steps))
    parser.add_argument("--only", metavar="ID", help="redo this model")
    args = parser.parse_args()
    step = steps[args.step]

    models = registry_models(arch)
    if args.only:
        models = [m for m in models if m["id"] == args.only]
        if not models:
            sys.exit(f"unknown {arch} model id {args.only}")
    failed = []
    for model in models:
        if not args.only and step.done(model):
            continue
        started = time.perf_counter()
        try:
            outcome = step.run(model)
            print(f"{model['id']}: {outcome or 'done'} ({time.perf_counter() - started:.0f} s)", flush=True)
        except (OSError, ValueError, subprocess.CalledProcessError) as error:
            failed.append(model["id"])
            # riff-stem reports the cause in its JSON on stdout.
            output = [text for text in (getattr(error, "stdout", None), getattr(error, "stderr", None)) if text]
            print("\n".join([f"{model['id']}: FAILED: {error}", *output]), flush=True)
    if failed:
        sys.exit(f"failed: {', '.join(failed)}")
