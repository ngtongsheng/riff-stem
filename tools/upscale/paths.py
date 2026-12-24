"""Scratch locations of the upscale spike: SSTEM_SCRATCH, else <repo>/scratch (D12)."""

import os
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SCRATCH = Path(os.environ.get("SSTEM_SCRATCH") or REPO / "scratch")
TEST_SET = SCRATCH / "musdb18hq" / "test"
UPSCALE = SCRATCH / "upscale"
CLIPS = UPSCALE / "clips"
CLIPS_JSON = UPSCALE / "clips.json"
APOLLO = UPSCALE / "apollo"
WEIGHTS = UPSCALE / "weights" / "pytorch_model.bin"
RESTORED = UPSCALE / "restored"
ONNX_FP32 = UPSCALE / "onnx" / "apollo.fp32.onnx"
