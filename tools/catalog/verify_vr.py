"""Compares every UVR VR Architecture model with audio-separator and measures its VRAM, into vr-parity.json.

Steps in order, all but the last resumable; --only <id> redoes one model. Build the release binary first.

    export RIFF_STEM_SCRATCH=<scratch> RIFF_STEM_CACHE=<scratch>/cache
    run="env -u PYTHONPATH uv run --project tools/reference python tools/catalog/verify_vr.py"
    $run reference                      # audio-separator on the CPU, window 320, aggression 5
    $run convert                        # .pth to ONNX on the CPU
    bash scripts/gpu.sh $run compare    # riff-stem on CUDA, batch 1

Then run tools/catalog/build.py to put status and VRAM into the registry. After another release build,
`bash scripts/gpu.sh $run scaling` prints, for one model per network size, what the planned batch does at window 320 and
what one chunk takes at window 1024 against the estimate batch planning uses.

MGM_HIGHEND_v4 has no result: its checkpoint predates PyTorch's zipfile format, which the converter's torch refuses to
load with weights_only=True, so riff-stem cannot convert it.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

import soundfile as sf

from parity import (
    MIX,
    REPO,
    RIFF_STEM,
    Results,
    Step,
    cache_dir,
    has_reference,
    plant_in_cache,
    run_step,
    separate_on_cuda,
    stem_snr_db,
)

RESULTS = Results(Path(__file__).with_name("vr-parity.json"))
# One model per network size: v4 with 16, 32 and 64 channels, v5.1 with 16, 48 and 64.
FAMILIES = {
    "13_SP-UVR-4B-44100-1",
    "1_HP-UVR",
    "8_HP2-UVR",
    "UVR-DeNoise-Lite",
    "UVR-De-Echo-Normal",
    "UVR-DeEcho-DeReverb",
}


def record_reference(model: dict) -> None:
    script = REPO / "tools" / "reference" / "record_vr.py"
    command = [sys.executable, str(script), "--model", model["id"]]
    subprocess.run(command, check=True, stdout=subprocess.DEVNULL)


def convert(model: dict) -> None:
    """Pulling verifies the planted checkpoint's sha256, converts it and deletes the cache's copy."""
    plant_in_cache(model)
    command = [str(RIFF_STEM), "models", "pull", model["id"], "--precision", "fp32", "--json"]
    subprocess.run(command, check=True, capture_output=True, text=True)


def is_converted(model: dict) -> bool:
    return (cache_dir(model) / f"{model['id']}.onnx.toml").exists()


def scaling(model: dict) -> dict:
    per_chunk = model["files"]["fp32"]["vram_per_chunk_mib"]
    with tempfile.TemporaryDirectory() as out:
        planned_mib, seconds = separate_on_cuda(model, Path(out))
        snr = stem_snr_db(model, Path(out))
        wide_mib, _ = separate_on_cuda(model, Path(out), "--window", "1024", "--max-memory", "1")
    return {
        "planned_batch": {"vram_mib": planned_mib, "real_time": round(sf.info(MIX).duration / seconds, 1), "snr_db": snr},
        "window_1024": {"vram_mib": wide_mib, "estimate_mib": per_chunk * 1024 // 320},
    }


if __name__ == "__main__":
    run_step(
        __doc__,
        "vr",
        {
            "reference": Step(record_reference, has_reference),
            "convert": Step(convert, is_converted),
            "compare": Step(RESULTS.record, RESULTS.has),
            "scaling": Step(scaling, lambda model: model["id"] not in FAMILIES),
        },
    )
