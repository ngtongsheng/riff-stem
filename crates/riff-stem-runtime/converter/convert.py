# /// script
# requires-python = "==3.12.*"
# dependencies = [
#     "onnx==1.20.0",
#     "torch==2.16.0",
# ]
#
# [tool.uv.sources]
# torch = { index = "pytorch-cpu", marker = "sys_platform == 'linux'" }
#
# [[tool.uv.index]]
# name = "pytorch-cpu"
# url = "https://download.pytorch.org/whl/cpu"
# explicit = true
# ///
"""Converts one UVR VR Architecture checkpoint (.pth) to ONNX.

The graph is the network's `predict_mask`: `[batch, 2, bins + 1, window]` magnitudes in, a mask of
`[batch, 2, bins + 1, window - 2 * offset]` out. Batch and window stay dynamic. riff-stem runs this through its
managed uv; the caller has verified the checkpoint's sha256.
"""

import argparse
import warnings
from pathlib import Path

import torch
from torch import nn

from vr_network import nets, nets_new

OPSET = 17
# Sizes of the dummy input; the exported graph does not keep them. Two items, so that no axis traces as 1.
TRACE_BATCH = 2
TRACE_WINDOW = 512
# UVR's network sizes that are v5.1 without listing `nout`.
V5_1_ARCH_SIZES = (56817, 218409)
DEFAULT_NOUT = 32
DEFAULT_NOUT_LSTM = 128


class MeanOverBins(nn.Module):
    """`AdaptiveAvgPool2d((1, None))`, which the exporter only accepts with a fixed window."""

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        return x.mean(dim=2, keepdim=True)


class MaskNetwork(nn.Module):
    def __init__(self, network: nn.Module) -> None:
        super().__init__()
        self.network = network

    def forward(self, magnitudes: torch.Tensor) -> torch.Tensor:
        return self.network.predict_mask(magnitudes)


def load_network(source: Path, bins: int, arch_size: int, nout: int | None, nout_lstm: int | None) -> MaskNetwork:
    """The network UVR builds for these sizes, with the checkpoint's weights."""
    if nout is not None or arch_size in V5_1_ARCH_SIZES:
        network = nets_new.CascadedNet(bins * 2, arch_size, nout or DEFAULT_NOUT, nout_lstm or DEFAULT_NOUT_LSTM)
    else:
        network = nets.determine_model_capacity(bins * 2, arch_size)
    network.load_state_dict(torch.load(source, map_location="cpu", weights_only=True), strict=True)
    return MaskNetwork(network).eval()


def make_exportable(network: nn.Module) -> None:
    for module in list(network.modules()):
        for name, child in list(module.named_children()):
            if isinstance(child, nn.AdaptiveAvgPool2d):
                if child.output_size != (1, None):
                    raise ValueError(f"unexpected pooling size {child.output_size}")
                setattr(module, name, MeanOverBins())


def export(network: MaskNetwork, target: Path, bins: int) -> None:
    make_exportable(network)
    with torch.no_grad(), warnings.catch_warnings():
        # The TorchScript exporter is deprecated, and warns about size checks that hold for every window.
        warnings.simplefilter("ignore")
        torch.onnx.export(
            network,
            (torch.rand(TRACE_BATCH, 2, bins + 1, TRACE_WINDOW),),
            str(target),
            input_names=["magnitudes"],
            output_names=["mask"],
            dynamic_axes={"magnitudes": {0: "batch", 3: "window"}, "mask": {0: "batch", 3: "frames"}},
            opset_version=OPSET,
            dynamo=False,
        )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--target", type=Path, required=True)
    parser.add_argument("--bins", type=int, required=True)
    parser.add_argument("--arch-size", type=int, required=True)
    parser.add_argument("--nout", type=int)
    parser.add_argument("--nout-lstm", type=int)
    args = parser.parse_args()

    network = load_network(args.source, args.bins, args.arch_size, args.nout, args.nout_lstm)
    export(network, args.target, args.bins)


if __name__ == "__main__":
    main()
