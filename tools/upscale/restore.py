"""Every lossy clip restored by Apollo with the product setting (D8), to restored/<codec>/NN.wav and NN.npy."""

import argparse
import json
import platform
from collections.abc import Callable

import numpy as np
import torch

from apollo_model import load_apollo
from clips import read, write
from fetch import CODE_COMMIT, WEIGHTS_SHA256
from paths import CLIPS, CLIPS_JSON, RESTORED
from spectra import RATE

CHUNK_S = 6
OVERLAP_S = 1
PAD_S = 1
BATCH = 1


def restore(model: torch.nn.Module, run_model: Callable, audio: np.ndarray, device: torch.device) -> np.ndarray:
    """(channels, samples) float32 in and out, through upstream's chunked overlap-add."""
    output = run_model(
        model,
        torch.from_numpy(np.ascontiguousarray(audio))[None],
        device,
        chunk_samples=CHUNK_S * RATE,
        overlap_samples=OVERLAP_S * RATE,
        chunk_batch_size=BATCH,
        chunk_pad_samples=PAD_S * RATE,
    )[0].numpy()
    if output.shape != audio.shape:
        raise ValueError(f"output is {output.shape}, input {audio.shape}")
    if not np.isfinite(output).all():
        raise ValueError("output has NaN or infinite samples")
    return output


def setting(device: torch.device) -> dict:
    return {
        "chunk_s": CHUNK_S,
        "overlap_s": OVERLAP_S,
        "pad_s": PAD_S,
        "batch": BATCH,
        "dtype": "float32",
        "tf32": False,
        "autocast": False,
        "device": device.type,
        "gpu": torch.cuda.get_device_name(device) if device.type == "cuda" else None,
        "python": platform.python_version(),
        "torch": torch.__version__,
        "cuda": torch.version.cuda,
        "cudnn": torch.backends.cudnn.version(),
        "numpy": np.__version__,
        "code_commit": CODE_COMMIT,
        "weights_sha256": WEIGHTS_SHA256,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--device", choices=("cuda", "cpu"), default="cuda")
    device = torch.device(parser.parse_args().device)
    torch.backends.cuda.matmul.allow_tf32 = False
    torch.backends.cudnn.allow_tf32 = False

    model = load_apollo().to(device)
    # Upstream's module is importable only once apollo_model has put the clone on sys.path.
    from inference import run_model

    manifest = json.loads(CLIPS_JSON.read_text(encoding="utf-8"))
    count = 0
    with torch.inference_mode():
        for codec in manifest["codecs"]:
            out = RESTORED / codec
            out.mkdir(parents=True, exist_ok=True)
            for clip in manifest["clips"]:
                audio = read(CLIPS / clip["versions"][codec]["file"])
                restored = restore(model, run_model, audio, device)
                write(out / f"{clip['id']}.wav", restored)
                np.save(out / f"{clip['id']}.npy", restored)
                count += 1
                print(f"{codec} {clip['id']}", flush=True)
    record = json.dumps(setting(device), indent=2) + "\n"
    (RESTORED / "restore.json").write_text(record, encoding="utf-8", newline="\n")
    print(f"{count} clips restored to {RESTORED}")


if __name__ == "__main__":
    main()
