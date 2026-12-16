"""Export the Mel-Band Roformer network core to ONNX (task 03, D5, D9).

The graph starts after the STFT and ends before the iSTFT. IO, both fp32 (D5):
    mix_spec  [batch, freq*2 + channel, frames, 2]  STFT of the stereo chunk, layout from params.json (D9)
    stem_spec [batch, freq*2 + channel, frames, 2]  the same spectrogram with the vocals mask applied
so the Rust side runs STFT -> model -> iSTFT with no mask bookkeeping. The band gather, the network, the band
scatter-add, the bands-per-bin average and the complex multiply all live inside the graph, in real arithmetic.

    env -u PYTHONPATH uv run --project tools/reference python tools/reference/export.py
    env -u PYTHONPATH uv run --project tools/reference python tools/reference/export.py --tiny

    env -u PYTHONPATH uv run --project tools/reference python tools/reference/export.py --fp16 SRC.onnx DST.onnx

Default run writes scratch/models/mel-roformer-vocals.{fp32,fp16}.onnx and scratch/ref/chunks/spec/
(cut-point tensors, checked against the recorded waveform chunks). --tiny writes fixtures/onnx/tiny.onnx only.
--fp16 only converts an existing fp32 graph (MDX-Net weights ship as the author's ONNX) to fp16 with fp32 IO.
"""

import argparse
import json
import logging
import os
from pathlib import Path

from paths import SCRATCH

REPO = Path(__file__).resolve().parents[2]
MODEL_DIR = SCRATCH / "models" / "audio-separator"
MODEL_FILE = "vocals_mel_band_roformer.ckpt"
CHUNKS_DIR = SCRATCH / "ref" / "chunks"
SPEC_DIR = CHUNKS_DIR / "spec"
FP32_PATH = SCRATCH / "models" / "mel-roformer-vocals.fp32.onnx"
FP16_PATH = SCRATCH / "models" / "mel-roformer-vocals.fp16.onnx"
TINY_PATH = REPO / "fixtures" / "onnx" / "tiny.onnx"
PARAMS = REPO / "fixtures" / "golden" / "dsp" / "params.json"
OPSET = 17
INPUT_NAME = "mix_spec"
OUTPUT_NAME = "stem_spec"
# Ops kept in fp32 inside the fp16 model; see docs/spike.md (export section) for why.
FP16_OP_BLOCK_LIST: list[str] = []
WAVEFORM_BAR_DB = 60.0

args_parser = argparse.ArgumentParser()
args_parser.add_argument("--tiny", action="store_true", help="only write fixtures/onnx/tiny.onnx")
args_parser.add_argument("--fp16", nargs=2, type=Path, metavar=("SRC", "DST"), help="only convert SRC to fp16 at DST")
ARGS = args_parser.parse_args()

# Export and reference tensors run on the CPU: deterministic and comparable with chunk*_out_cpu.npy.
os.environ["CUDA_VISIBLE_DEVICES"] = "-1"
os.environ["TQDM_DISABLE"] = "1"

import numpy as np  # noqa: E402
import onnx  # noqa: E402
import torch  # noqa: E402
from torch import nn  # noqa: E402

from metrics import snr_db  # noqa: E402


class RoformerCore(nn.Module):
    """MelBandRoformer.forward between the STFT and the iSTFT, with fixed frame count and dynamic batch."""

    def __init__(self, model: nn.Module, frames: int):
        super().__init__()
        if model.num_stems != 1 or not model.stereo:
            raise SystemExit("export expects a stereo single-stem model")
        self.model = model
        self.frames = frames
        self.num_bands = len(model.num_freqs_per_band)
        self.dim = model.band_split.to_features[0][1].out_features

        freq_indices = model.freq_indices.cpu()
        rows = int(freq_indices.max()) + 1
        selected = len(freq_indices)
        self.selected = selected
        self.rows = rows
        self.register_buffer("freq_indices", freq_indices, persistent=False)

        # scatter_add over freq_indices as a gather + sum: row r sums the mask entries p with freq_indices[p] == r.
        # Short groups point at index `selected`, a zero row appended to the mask. Gather is supported by every
        # execution provider; ScatterElements with reduction is not.
        counts = torch.bincount(freq_indices, minlength=rows)
        per_row = int(counts.max())
        sources = torch.full((rows, per_row), selected, dtype=torch.long)
        filled = [0] * rows
        for position, row in enumerate(freq_indices.tolist()):
            sources[row, filled[row]] = position
            filled[row] += 1
        self.register_buffer("mask_sources", sources.reshape(-1), persistent=False)
        self.per_row = per_row

        denom = model.num_bands_per_freq.cpu().repeat_interleave(2).clamp(min=1e-8).to(torch.float32)
        self.register_buffer("mask_denom", denom.reshape(1, rows, 1, 1), persistent=False)

    def forward(self, mix_spec: torch.Tensor) -> torch.Tensor:
        frames, bands, dim = self.frames, self.num_bands, self.dim

        x = mix_spec.index_select(1, self.freq_indices)
        x = x.permute(0, 2, 1, 3).reshape(-1, frames, self.selected * 2)
        x = self.model.band_split(x)

        for time_transformer, freq_transformer in self.model.layers:
            x = x.permute(0, 2, 1, 3).reshape(-1, frames, dim)
            x = time_transformer(x)
            x = x.reshape(-1, bands, frames, dim).permute(0, 2, 1, 3).reshape(-1, bands, dim)
            x = freq_transformer(x)
            x = x.reshape(-1, frames, bands, dim)

        masks = self.model.mask_estimators[0](x)
        masks = masks.reshape(-1, frames, self.selected, 2).permute(0, 2, 1, 3)
        masks = torch.cat([masks, torch.zeros_like(masks[:, :1])], dim=1)
        masks = masks.index_select(1, self.mask_sources)
        masks = masks.reshape(-1, self.rows, self.per_row, frames, 2).sum(dim=2) / self.mask_denom

        spec_re, spec_im = mix_spec[..., 0], mix_spec[..., 1]
        mask_re, mask_im = masks[..., 0], masks[..., 1]
        return torch.stack([spec_re * mask_re - spec_im * mask_im, spec_re * mask_im + spec_im * mask_re], dim=-1)


class TinyCore(nn.Module):
    """CI stand-in with the real IO contract: a per-bin complex mask from two small layers, deterministic weights."""

    def __init__(self):
        super().__init__()
        torch.manual_seed(0)
        self.hidden = nn.Linear(2, 8)
        self.out = nn.Linear(8, 2)

    def forward(self, mix_spec: torch.Tensor) -> torch.Tensor:
        masks = self.out(torch.tanh(self.hidden(mix_spec)))
        spec_re, spec_im = mix_spec[..., 0], mix_spec[..., 1]
        mask_re, mask_im = masks[..., 0], masks[..., 1]
        return torch.stack([spec_re * mask_re - spec_im * mask_im, spec_re * mask_im + spec_im * mask_re], dim=-1)


def export(module: nn.Module, example: torch.Tensor, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    torch.onnx.export(
        module,
        (example,),
        str(path),
        input_names=[INPUT_NAME],
        output_names=[OUTPUT_NAME],
        dynamic_axes={INPUT_NAME: {0: "batch"}, OUTPUT_NAME: {0: "batch"}},
        opset_version=OPSET,
        dynamo=False,
        do_constant_folding=True,
    )
    # The tracer loses the static output shape through the batch-dynamic reshapes; output shape = input shape (D5).
    model = onnx.load(str(path))
    for dim, size in zip(model.graph.output[0].type.tensor_type.shape.dim[1:], example.shape[1:]):
        dim.Clear()
        dim.dim_value = size
    onnx.save(model, str(path))
    onnx.checker.check_model(str(path), full_check=True)


def model_layout_stft(waveform: torch.Tensor, model: nn.Module) -> torch.Tensor:
    """[channels, samples] -> [1, freq*2 + channel, frames, 2], exactly as MelBandRoformer.forward builds it."""
    window = model.stft_window_fn()
    spec = torch.view_as_real(torch.stft(waveform, **model.stft_kwargs, window=window, return_complex=True))
    channels, freqs, frames, _ = spec.shape
    return spec.permute(1, 0, 2, 3).reshape(1, freqs * channels, frames, 2)


def model_layout_istft(spec: torch.Tensor, model: nn.Module) -> torch.Tensor:
    """[1, freq*2 + channel, frames, 2] -> [channels, samples]."""
    _, rows, frames, _ = spec.shape
    per_channel = spec[0].reshape(rows // 2, 2, frames, 2).permute(1, 0, 2, 3).contiguous()
    return torch.istft(torch.view_as_complex(per_channel), **model.stft_kwargs, window=model.stft_window_fn())


def load_model() -> nn.Module:
    from audio_separator.separator import Separator

    separator = Separator(
        log_level=logging.WARNING,
        model_file_dir=str(MODEL_DIR),
        output_dir=str(SCRATCH / "ref" / "export-unused"),
        use_autocast=False,
        use_native_fp16=False,
        use_torch_compile=False,
    )
    separator.load_model(MODEL_FILE)
    model = separator.model_instance.model_run
    model.eval()
    return model


def record_cut_points(core: RoformerCore, model: nn.Module) -> dict:
    """Run the wrapper on the recorded waveform chunks, save its IO and check STFT + wrapper + iSTFT."""
    chunks = json.loads((CHUNKS_DIR / "chunks.json").read_text())
    SPEC_DIR.mkdir(parents=True, exist_ok=True)
    results = {}
    for idx in chunks["indices"]:
        waveform = torch.from_numpy(np.load(CHUNKS_DIR / f"chunk{idx}_in.npy"))
        with torch.no_grad():
            spec_in = model_layout_stft(waveform, model)
            spec_out = core(spec_in)
            recon = model_layout_istft(spec_out, model)
        np.save(SPEC_DIR / f"chunk{idx}_spec_in.npy", spec_in.numpy())
        np.save(SPEC_DIR / f"chunk{idx}_spec_out.npy", spec_out.numpy())
        reference = np.load(CHUNKS_DIR / f"chunk{idx}_out_cpu.npy")
        snr = snr_db(reference, recon.numpy())
        results[str(idx)] = {"waveform_snr_db_vs_recorded_cpu": snr}
        print(f"chunk {idx}: wrapper + STFT/iSTFT vs recorded waveform SNR {snr:.2f} dB")
        if snr < WAVEFORM_BAR_DB:
            raise SystemExit(f"chunk {idx}: {snr:.2f} dB < {WAVEFORM_BAR_DB} dB, wrapper does not match the model")
    (SPEC_DIR / "spec.json").write_text(
        json.dumps({"input": INPUT_NAME, "output": OUTPUT_NAME, "shape": list(spec_in.shape), "chunks": results}, indent=2)
    )
    return results


def write_fp16(src: Path, dst: Path) -> None:
    from onnxconverter_common import float16

    fp16 = float16.convert_float_to_float16(
        onnx.load(str(src)), keep_io_types=True, op_block_list=[*float16.DEFAULT_OP_BLOCK_LIST, *FP16_OP_BLOCK_LIST]
    )
    # onnxconverter-common 1.16 retypes the outputs of the exporter's no-op Cast(to=FLOAT) nodes (RMSNorm,
    # rotary, attention scale) to fp16 but leaves their `to` attribute, which fails type inference.
    fp16_values = {v.name for v in fp16.graph.value_info if v.type.tensor_type.elem_type == onnx.TensorProto.FLOAT16}
    for node in fp16.graph.node:
        if node.op_type == "Cast" and node.output[0] in fp16_values:
            for attr in node.attribute:
                if attr.name == "to" and attr.i == onnx.TensorProto.FLOAT:
                    attr.i = onnx.TensorProto.FLOAT16
    onnx.save(fp16, str(dst))
    onnx.checker.check_model(str(dst), full_check=True)


def main() -> None:
    torch.set_grad_enabled(False)
    if ARGS.fp16:
        src, dst = ARGS.fp16
        write_fp16(src, dst)
        print(f"{dst}: {dst.stat().st_size} bytes")
        return
    if ARGS.tiny:
        params = json.loads(PARAMS.read_text())
        rows, frames = params["freq_bins"] * 2, params["dim_t"]
        export(TinyCore().eval(), torch.randn(1, rows, frames, 2), TINY_PATH)
        print(f"{TINY_PATH}: {TINY_PATH.stat().st_size} bytes, input [batch, {rows}, {frames}, 2]")
        return

    model = load_model()
    chunk_size = json.loads((CHUNKS_DIR / "chunks.json").read_text())["chunk_size"]
    frames = chunk_size // model.stft_kwargs["hop_length"] + 1
    core = RoformerCore(model, frames).eval()

    record_cut_points(core, model)
    example = torch.from_numpy(np.load(SPEC_DIR / "chunk0_spec_in.npy"))
    export(core, example, FP32_PATH)
    print(f"{FP32_PATH}: {FP32_PATH.stat().st_size} bytes")
    write_fp16(FP32_PATH, FP16_PATH)
    print(f"{FP16_PATH}: {FP16_PATH.stat().st_size} bytes")


if __name__ == "__main__":
    main()
