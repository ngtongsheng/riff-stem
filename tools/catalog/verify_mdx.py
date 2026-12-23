"""Compares every UVR MDX-Net model with audio-separator and measures its VRAM, into mdx-parity.json.

Two steps, both resumable; --only <id> redoes one model. Build the release binary first.

    export RIFF_STEM_SCRATCH=<scratch> RIFF_STEM_CACHE=<scratch>/cache
    run="env -u PYTHONPATH uv run --project tools/reference python tools/catalog/verify_mdx.py"
    $run reference                      # audio-separator on the CPU, under a minute per model
    bash scripts/gpu.sh $run compare    # riff-stem on CUDA, batch 1

Then run tools/catalog/build.py to put status and VRAM into the registry.
"""

import subprocess
import sys
from pathlib import Path

from parity import REPO, SCRATCH, UVR_MODELS, Results, Step, has_reference, plant, plant_in_cache, reference_dir, run_step

RESULTS = Results(Path(__file__).with_name("mdx-parity.json"))


def record_reference(model: dict) -> None:
    file = model["files"]["fp32"]["file"]
    plant(UVR_MODELS / file, SCRATCH / "models" / "audio-separator" / file)
    script = REPO / "tools" / "reference" / "record_mdx.py"
    args = ["--quick", "--model", file, "--segment-size", str(model["chunk"]["dim_t"]), "--out", reference_dir(model).name]
    subprocess.run([sys.executable, str(script), *args], check=True, stdout=subprocess.DEVNULL)


def compare(model: dict) -> dict:
    plant_in_cache(model)
    return RESULTS.record(model)


if __name__ == "__main__":
    run_step(__doc__, "mdx-net", {"reference": Step(record_reference, has_reference), "compare": Step(compare, RESULTS.has)})
