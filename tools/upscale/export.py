"""Export Apollo's network to fp32 ONNX, without STFT and iSTFT (D9), to onnx/apollo.fp32.onnx.

IO, both float32, last axis [real, imag], batch = channels, batch and frames dynamic:
    spec      [batch, 442, frames, 2]  torch.stft of the chunk, n_fft 882, hop 441, periodic Hann
    restored  [batch, 442, frames, 2]  the spectrum to hand to torch.istft

Before the export the wrapper has to match the untouched model on one padded chunk. Runs on the CPU.
"""

import hashlib

import onnx
import torch
from torch import nn
from torch.onnx import symbolic_helper

from apollo_model import load_apollo
from clips import read
from paths import CLIPS, ONNX_FP32
from restore import CHUNK_S, PAD_S
from spectra import RATE

OPSET = 17
INPUT_NAME = "spec"
OUTPUT_NAME = "restored"
EXAMPLE_CLIP = CLIPS / "01.aac-128.wav"
MAX_WRAPPER_DIFFERENCE = 1e-5


class ApolloCore(nn.Module):
    """Apollo.forward between the STFT and the iSTFT, in real arithmetic, on upstream's own layers."""

    def __init__(self, model: nn.Module):
        super().__init__()
        self.model = model
        # Partly NumPy integers upstream, which the tracer cannot take.
        self.band_widths = [int(width) for width in model.band_width]

    def forward(self, spec: torch.Tensor) -> torch.Tensor:
        features = []
        for band, normalise in zip(torch.split(spec, self.band_widths, dim=1), self.model.BN):
            real, imag = band[..., 0], band[..., 1]
            power = (real.square() + imag.square()).sum(1, keepdim=True)
            level = (power + self.model.eps).sqrt()
            features.append(normalise(torch.cat([real / level, imag / level, torch.log(level)], dim=1)))
        feature = self.model.net(torch.stack(features, dim=1))

        bands = []
        for index, (width, output) in enumerate(zip(self.band_widths, self.model.output)):
            real, imag = output(feature[:, index]).split(width, dim=1)
            bands.append(torch.stack([real, imag], dim=-1))
        return torch.cat(bands, dim=1)


def matrix_transpose(graph, tensor):
    """ONNX for Tensor.mT, which upstream's attention uses and torch's exporter does not know."""
    axes = list(range(symbolic_helper._get_tensor_rank(tensor)))
    return graph.op("Transpose", tensor, perm_i=[*axes[:-2], axes[-1], axes[-2]])


def to_spectrum(audio: torch.Tensor, model: nn.Module) -> torch.Tensor:
    window = torch.hann_window(model.win)
    spectrum = torch.stft(audio, n_fft=model.win, hop_length=model.stride, window=window, return_complex=True)
    return torch.view_as_real(spectrum)


def to_audio(spec: torch.Tensor, model: nn.Module, length: int) -> torch.Tensor:
    window = torch.hann_window(model.win)
    spectrum = torch.view_as_complex(spec.contiguous())
    return torch.istft(spectrum, n_fft=model.win, hop_length=model.stride, window=window, length=length)


def check_wrapper(core: ApolloCore, audio: torch.Tensor, spec: torch.Tensor) -> None:
    expected = core.model(audio[None])[0]
    difference = float((to_audio(core(spec), core.model, audio.shape[-1]) - expected).abs().max())
    print(f"wrapper against Apollo, max waveform difference: {difference:.2e} (limit {MAX_WRAPPER_DIFFERENCE:.0e})")
    if not difference <= MAX_WRAPPER_DIFFERENCE:
        raise SystemExit("the wrapper does not match the model")


def export(core: ApolloCore, spec: torch.Tensor) -> None:
    ONNX_FP32.parent.mkdir(parents=True, exist_ok=True)
    torch.onnx.register_custom_op_symbolic("aten::mT", matrix_transpose, OPSET)
    axes = {0: "batch", 2: "frames"}
    torch.onnx.export(
        core,
        (spec,),
        str(ONNX_FP32),
        input_names=[INPUT_NAME],
        output_names=[OUTPUT_NAME],
        dynamic_axes={INPUT_NAME: axes, OUTPUT_NAME: axes},
        opset_version=OPSET,
        dynamo=False,
        do_constant_folding=True,
    )
    onnx.checker.check_model(str(ONNX_FP32), full_check=True)
    print("onnx.checker: passed")


def main() -> None:
    torch.set_grad_enabled(False)
    model = load_apollo()
    audio = torch.from_numpy(read(EXAMPLE_CLIP)[:, : (CHUNK_S + 2 * PAD_S) * RATE].copy())
    spec = to_spectrum(audio, model)
    core = ApolloCore(model).eval()
    check_wrapper(core, audio, spec)
    export(core, spec)
    content = ONNX_FP32.read_bytes()
    print(f"{ONNX_FP32}: {len(content)} bytes, sha256 {hashlib.sha256(content).hexdigest()}")


if __name__ == "__main__":
    main()
