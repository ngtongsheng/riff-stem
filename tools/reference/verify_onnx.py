"""Check the exported ONNX models against the PyTorch cut-point tensors on the ORT CPU EP (task 03, D1).

    env -u PYTHONPATH uv run --project tools/reference python tools/reference/verify_onnx.py

Reads scratch/ref/chunks/spec/ (written by export.py) and scratch/models/mel-roformer-vocals.{fp32,fp16}.onnx.
Writes scratch/ref/chunks/spec/verify.json and fails when fp32 misses the bar (SNR >= 60 dB or max abs err <= 2e-4).
Also checks fixtures/onnx/tiny.onnx and the dynamic batch dimension.
"""

import hashlib
import json
from collections import Counter
from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort

from metrics import snr_db
from paths import REPO, SCRATCH

SPEC_DIR = SCRATCH / "ref" / "chunks" / "spec"
MODELS = {
    "fp32": SCRATCH / "models" / "mel-roformer-vocals.fp32.onnx",
    "fp16": SCRATCH / "models" / "mel-roformer-vocals.fp16.onnx",
}
TINY_PATH = REPO / "fixtures" / "onnx" / "tiny.onnx"
FP32_SNR_BAR_DB = 60.0
FP32_MAX_ABS_BAR = 2e-4


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def describe(path: Path) -> dict:
    model = onnx.load(str(path), load_external_data=False)
    ops = Counter(node.op_type for node in model.graph.node)

    def io(values):
        return [
            {
                "name": v.name,
                "dtype": onnx.TensorProto.DataType.Name(v.type.tensor_type.elem_type).lower(),
                "shape": [d.dim_param or d.dim_value for d in v.type.tensor_type.shape.dim],
            }
            for v in values
        ]

    return {
        "file": str(path.relative_to(REPO if path.is_relative_to(REPO) else SCRATCH.parent)).replace("\\", "/"),
        "bytes": path.stat().st_size,
        "sha256": sha256(path),
        "opset": max(o.version for o in model.opset_import if o.domain in ("", "ai.onnx")),
        "node_count": len(model.graph.node),
        "op_types": dict(sorted(ops.items())),
        "inputs": io(model.graph.input),
        "outputs": io(model.graph.output),
    }


def session(path: Path) -> ort.InferenceSession:
    return ort.InferenceSession(str(path), providers=["CPUExecutionProvider"])


def compare(reference: np.ndarray, output: np.ndarray) -> dict:
    return {
        "snr_db": snr_db(reference, output),
        "max_abs_err": float(np.max(np.abs(reference.astype(np.float64) - output))),
        "finite": bool(np.all(np.isfinite(output))),
    }


def main() -> None:
    chunk_ids = sorted(int(p.name[5:-12]) for p in SPEC_DIR.glob("chunk*_spec_in.npy"))
    if not chunk_ids:
        raise SystemExit(f"no cut-point tensors in {SPEC_DIR}; run export.py first")
    inputs = {i: np.load(SPEC_DIR / f"chunk{i}_spec_in.npy") for i in chunk_ids}
    references = {i: np.load(SPEC_DIR / f"chunk{i}_spec_out.npy") for i in chunk_ids}

    report = {"execution_provider": "CPUExecutionProvider", "onnxruntime": ort.__version__, "models": {}}
    for precision, path in MODELS.items():
        sess = session(path)
        input_name, output_name = sess.get_inputs()[0].name, sess.get_outputs()[0].name
        chunks = {}
        for i in chunk_ids:
            (output,) = sess.run([output_name], {input_name: inputs[i]})
            chunks[str(i)] = compare(references[i], output)
            print(f"{precision} chunk {i}: {chunks[str(i)]}")
        entry = {**describe(path), "chunks": chunks}
        if precision == "fp32":
            batch = np.concatenate([inputs[i] for i in chunk_ids[:2]], axis=0)
            (output,) = sess.run([output_name], {input_name: batch})
            entry["batch2_vs_batch1_max_abs_err"] = float(
                max(np.max(np.abs(output[k : k + 1] - references[i])) for k, i in enumerate(chunk_ids[:2]))
            )
            print(f"fp32 batch 2: max abs err vs PyTorch {entry['batch2_vs_batch1_max_abs_err']:.3e}")
        report["models"][precision] = entry
        del sess

    tiny = session(TINY_PATH)
    tiny_shape = [d if isinstance(d, int) else 3 for d in tiny.get_inputs()[0].shape]
    (tiny_out,) = tiny.run(None, {tiny.get_inputs()[0].name: np.ones(tiny_shape, dtype=np.float32)})
    report["tiny"] = {**describe(TINY_PATH), "batch3_output_shape": list(tiny_out.shape)}

    (SPEC_DIR / "verify.json").write_text(json.dumps(report, indent=2))
    failed = [
        i
        for i, c in report["models"]["fp32"]["chunks"].items()
        if not c["finite"] or (c["snr_db"] < FP32_SNR_BAR_DB and c["max_abs_err"] > FP32_MAX_ABS_BAR)
    ]
    if failed:
        raise SystemExit(f"fp32 ONNX misses the bar on chunks {failed}")
    print("fp32 ONNX within bar on all chunks")


if __name__ == "__main__":
    main()
