"""Apollo with the pinned weights, from the clone fetch.py made (D2, D3). Shared by the restore and export scripts.

Importing this puts the clone on sys.path, so upstream modules (`look2hear`, `inference`) import after it.
"""

import sys
import typing
from collections import defaultdict

import torch
from omegaconf import DictConfig, ListConfig
from omegaconf.base import ContainerMetadata, Metadata
from omegaconf.nodes import AnyNode
from torch.torch_version import TorchVersion

from paths import APOLLO, WEIGHTS
from spectra import RATE

# What the checkpoint names besides tensors. Upstream unpickles anything (weights_only=False); this does not.
CHECKPOINT_GLOBALS = [
    DictConfig,
    ListConfig,
    ContainerMetadata,
    Metadata,
    AnyNode,
    TorchVersion,
    typing.Any,
    defaultdict,
    dict,
    list,
    int,
]

sys.path.append(str(APOLLO))


def load_apollo() -> torch.nn.Module:
    """The official model on the CPU, in eval mode."""
    from look2hear.models.apollo import Apollo

    torch.serialization.add_safe_globals(CHECKPOINT_GLOBALS)
    checkpoint = torch.load(WEIGHTS, map_location="cpu", weights_only=True)
    model = Apollo(sr=RATE, win=20, feature_dim=256, layer=6)
    model.load_state_dict(checkpoint["state_dict"], strict=True)
    return model.eval()
