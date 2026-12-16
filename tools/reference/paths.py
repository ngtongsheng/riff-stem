"""Scratch location shared by the reference scripts: RIFF_STEM_SCRATCH, else <repo>/scratch."""

import os
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SCRATCH = Path(os.environ.get("RIFF_STEM_SCRATCH") or REPO / "scratch")
