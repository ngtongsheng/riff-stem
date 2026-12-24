"""Scratch location shared by the reference scripts: SSTEM_SCRATCH, else <repo>/scratch."""

import os
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SCRATCH = Path(os.environ.get("SSTEM_SCRATCH") or REPO / "scratch")
