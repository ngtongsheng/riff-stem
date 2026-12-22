"""Compares every UVR MDX-Net model with audio-separator and measures its VRAM, into mdx-parity.json.

Two steps, both resumable; --only <id> redoes one model. Build the release binary first.

    export RIFF_STEM_SCRATCH=<scratch> RIFF_STEM_CACHE=<scratch>/cache
    run="env -u PYTHONPATH uv run --project tools/reference python tools/catalog/verify_mdx.py"
    $run reference                      # audio-separator on the CPU, under a minute per model
    bash scripts/gpu.sh $run compare    # riff-stem on CUDA, batch 1

Then run tools/catalog/build.py to put status and VRAM into the registry.
"""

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
from pathlib import Path

import soundfile as sf

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "reference"))
from metrics import snr_db  # noqa: E402
from paths import SCRATCH  # noqa: E402

REGISTRY = REPO / "crates" / "riff-stem-runtime" / "registry" / "uvr-models.toml"
RESULTS = Path(__file__).with_name("mdx-parity.json")
RIFF_STEM = REPO / "target" / "release" / ("riff-stem.exe" if os.name == "nt" else "riff-stem")
UVR_MODELS = SCRATCH / "models" / "uvr"
MIX = SCRATCH / "eval" / "mix.wav"
# A VRAM figure counts only if idle use moved less than this over the run: desktop apps share the GPU.
MAX_IDLE_DRIFT_MIB = 32
VRAM_ATTEMPTS = 6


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


def reference_dir(model: dict) -> Path:
    return SCRATCH / "ref" / f"uvr-{model['id']}"


def record_reference(model: dict) -> None:
    file = model["files"]["fp32"]["file"]
    plant(UVR_MODELS / file, SCRATCH / "models" / "audio-separator" / file)
    script = REPO / "tools" / "reference" / "record_mdx.py"
    args = ["--quick", "--model", file, "--segment-size", str(model["chunk"]["dim_t"]), "--out", reference_dir(model).name]
    subprocess.run([sys.executable, str(script), *args], check=True, stdout=subprocess.DEVNULL)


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


def compare(model: dict) -> dict:
    fp32 = model["files"]["fp32"]
    plant(UVR_MODELS / fp32["file"], Path(os.environ["RIFF_STEM_CACHE"]) / "models" / model["id"] / fp32["file"])
    reference = json.loads((reference_dir(model) / "quick.json").read_text())
    if reference["model_sha256"] != fp32["sha256"]:
        raise ValueError("the reference was recorded with another model file")
    with tempfile.TemporaryDirectory() as out:
        # A 1 MiB memory budget plans batch 1.
        command = [str(RIFF_STEM), "separate", str(MIX), "--model", model["id"], "--out", out, "--json", "--force"]
        command += ["--device", "cuda", "--precision", "fp32", "--max-memory", "1"]
        for _ in range(VRAM_ATTEMPTS):
            with VramPeak() as vram:
                subprocess.run(command, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            if vram.drift_mib < MAX_IDLE_DRIFT_MIB:
                break
        else:
            raise ValueError(f"idle VRAM never held still over {VRAM_ATTEMPTS} runs")
        snr = {}
        # Both list the network's own stem first.
        for stem, reference_file in zip(model["stems"], reference["stems"].values(), strict=True):
            want, _ = sf.read(reference_dir(model) / "file-pipeline" / reference_file, dtype="float32", always_2d=True)
            got, _ = sf.read(Path(out) / f"mix.{stem}.wav", dtype="float32", always_2d=True)
            snr[stem] = round(snr_db(want, got), 2)
    return {"sha256": fp32["sha256"], "snr_db": snr, "vram_per_chunk_mib": vram.peak_mib}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("step", choices=["reference", "compare"])
    parser.add_argument("--only", metavar="ID", help="redo this model")
    args = parser.parse_args()

    models = tomllib.loads(REGISTRY.read_text(encoding="utf-8"))["model"]
    order = [m["id"] for m in models]
    if args.only and args.only not in order:
        sys.exit(f"unknown model id {args.only}")
    results = json.loads(RESULTS.read_text()) if RESULTS.exists() else {}

    failed = []
    for model in models:
        model_id = model["id"]
        if args.only:
            if model_id != args.only:
                continue
        elif args.step == "reference":
            if (reference_dir(model) / "quick.json").exists():
                continue
        elif model_id in results:
            continue
        started = time.perf_counter()
        try:
            if args.step == "reference":
                record_reference(model)
                print(f"{model_id}: recorded in {time.perf_counter() - started:.0f} s", flush=True)
            else:
                results[model_id] = compare(model)
                ordered = {i: results[i] for i in order if i in results}
                RESULTS.write_text(json.dumps(ordered, indent=2) + "\n", newline="\n")
                print(f"{model_id}: {results[model_id]}", flush=True)
        except (OSError, ValueError, subprocess.CalledProcessError) as error:
            failed.append(model_id)
            print(f"{model_id}: FAILED: {error}\n{getattr(error, 'stderr', None) or ''}", flush=True)
    if failed:
        sys.exit(f"failed: {', '.join(failed)}")


if __name__ == "__main__":
    main()
