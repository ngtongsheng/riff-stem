"""VR Architecture goldens (L9 #03): band split and merge, aggression, post-process and test-time augmentation.

Committed set (< 300 KB) -> fixtures/golden/vr/

Everything is recorded from audio-separator's own spec_utils on synthetic data, with polyphase resampling for every band
(D7). The loops around it that live in VRSeparator (loading_mix, the windows and averaging of inference_vr) are
re-implemented here: importing that class would import the VR network, which these goldens do not need. No model is used.

Tensors are raw little-endian float32, row-major, thinned to every n-th value; params.json has full shapes and strides.

    uv run --project tools/reference python tools/reference/goldens_vr.py
"""

import json
import os
import sys
from importlib import resources
from types import SimpleNamespace

from paths import REPO

# Goldens are CPU-only and must not wake the GPU or the AI stack.
os.environ["CUDA_VISIBLE_DEVICES"] = "-1"

import librosa  # noqa: E402
import numpy as np  # noqa: E402
from audio_separator.separator.uvr_lib_v5 import spec_utils  # noqa: E402

from goldens import SAMPLE_RATE, synth_signal  # noqa: E402

OUT_DIR = REPO / "fixtures" / "golden" / "vr"
SIGNAL_LEN = 8192
RES_TYPE = "polyphase"
# Odd, so both the real and the imaginary parts are sampled.
WAVE_STRIDE = 13
SPEC_STRIDE = 97
MASK_STRIDE = 7

# (layout, v5.1)
LAYOUTS = (
    ("1band_sr33075_hl384", False),
    ("2band_32000", False),
    ("3band_44100_mid", False),
    ("3band_44100_msb2", False),
    ("4band_44100", False),
    ("4band_v3", True),
    ("4band_v3_sn", True),
)
POST_PROCESS_THRESHOLD = 0.2
AGGRESSIONS = (30, 0, -30)
SPLIT_ROW = 5
# Frames that pass the threshold: the first run touches frame 0, the third starts within a fade of the second, the fourth
# is too short, the last reaches the final frame.
RUNS = ((0, 90), (150, 230), (240, 330), (350, 380), (420, 500))
WINDOW, OFFSET = 48, 8


def write_thinned(name: str, values: np.ndarray, stride: int) -> dict:
    if np.iscomplexobj(values):
        values = np.stack([values.real, values.imag], axis=-1)
    if not np.isfinite(values).all():
        raise SystemExit(f"{name}: values must be finite")
    values.reshape(-1)[::stride].astype("<f4").tofile(OUT_DIR / f"{name}.f32")
    return {"shape": list(values.shape), "stride": stride}


def wave_grid(channels: int, rows: int, frames: int) -> np.ndarray:
    """sin(0.37 f + 0.11 t + c), the pattern every synthetic mask is built from."""
    c, f, t = np.ogrid[:channels, :rows, :frames]
    return np.sin(0.37 * f + 0.11 * t + c)


def load_layout(name: str) -> SimpleNamespace:
    """The fields ModelParameters would hold, read from the layout's JSON data file."""
    root = resources.files("audio_separator.separator.uvr_lib_v5")
    param = json.loads((root / "vr_network" / "modelparams" / f"{name}.json").read_text())
    param["band"] = {int(number): band for number, band in param["band"].items()}
    param.setdefault("bins", param.get("n_bins"))
    for flag in ("mid_side", "mid_side_b2", "reverse"):
        param.setdefault(flag, False)
    return SimpleNamespace(param=param)


def record_layout(name: str, v51: bool, signal: np.ndarray) -> dict:
    layout = load_layout(name)
    bands = layout.param["band"]
    files, specs, wave, rate = {}, {}, signal, SAMPLE_RATE
    for number in sorted(bands, reverse=True):
        band = bands[number]
        if band["sr"] != rate:
            wave = librosa.resample(wave, orig_sr=rate, target_sr=band["sr"], res_type=RES_TYPE)
            rate = band["sr"]
        files[f"{name}_band{number}"] = write_thinned(f"{name}_band{number}", wave, WAVE_STRIDE)
        specs[number] = spec_utils.wave_to_spectrogram(wave, band["hl"], band["n_fft"], layout, band=number, is_v51_model=v51)
    combined = spec_utils.combine_spectrograms(specs, layout, is_v51_model=v51)
    files[f"{name}_combined"] = write_thinned(f"{name}_combined", combined, SPEC_STRIDE)

    # A mask between the split and the merge, so band edges do not simply cancel out.
    mask = (0.5 + 0.4 * wave_grid(*combined.shape)).astype(np.float32)
    merged = spec_utils.cmb_spectrogram_to_wave(combined * mask, layout, is_v51_model=v51)
    files[f"{name}_merged"] = write_thinned(f"{name}_merged", merged, WAVE_STRIDE)
    return {"v5_1": v51, "files": files}


def record_aggression() -> dict:
    files = {}
    for aggression in AGGRESSIONS:
        for stem, non_accompaniment in (("accompaniment", False), ("other", True)):
            mask = (0.5 + 0.45 * wave_grid(2, 12, 40)).astype(np.float32)
            settings = {"value": float(aggression / 100), "split_bin": SPLIT_ROW, "aggr_correction": None}
            name = f"aggression_{aggression}_{stem}"
            files[name] = write_thinned(name, spec_utils.adjust_aggr(mask, non_accompaniment, settings), MASK_STRIDE)
    return files


def record_post_process() -> dict:
    files = {}
    grid = wave_grid(2, 6, RUNS[-1][1])
    for name, runs in (("post_process_hit", RUNS), ("post_process_short_run", RUNS[3:4]), ("post_process_no_hit", ())):
        mask = 0.1 + 0.05 * grid
        for start, stop in runs:
            mask[:, :, start:stop] = 0.6 + 0.3 * grid[:, :, start:stop]
        before = mask.astype(np.float32)
        after = spec_utils.merge_artifacts(before.copy(), thres=POST_PROCESS_THRESHOLD)
        if np.array_equal(before, after) == (name == "post_process_hit"):
            raise SystemExit(f"{name}: unexpected effect on the mask")
        files[name] = write_thinned(name, after, MASK_STRIDE)
    return files


def run_windows(padded: np.ndarray, roi: int) -> np.ndarray:
    """_execute of inference_vr with a gain that depends on the frame inside the window in place of the network."""
    masks = []
    for index in range((padded.shape[2] - 2 * OFFSET) // roi):
        window = padded[:, :, index * roi : index * roi + WINDOW]
        middle = window[:, :, OFFSET : WINDOW - OFFSET]
        masks.append(middle * (0.5 + 0.4 * wave_grid(*middle.shape)).astype(np.float32))
    return np.concatenate(masks, axis=2)


def record_windows() -> dict:
    files = {}
    # The second length is a whole number of rois, where the reference pads by one more.
    for frames in (100, 96):
        c, f, t = np.ogrid[:2, :5, :frames]
        spec = (np.sin(0.37 * f + 0.11 * t + c) + 1j * np.cos(0.23 * f - 0.07 * t + 2 * c)).astype(np.complex64)
        magnitude, _ = spec_utils.preprocess(spec)
        left, right, roi = spec_utils.make_padding(frames, WINDOW, OFFSET)

        def one_pass(extra: int) -> np.ndarray:
            padded = np.pad(magnitude, ((0, 0), (0, 0), (left + extra, right + extra)), mode="constant")
            padded /= padded.max()
            return run_windows(padded, roi)[:, :, extra:][:, :, :frames]

        single = one_pass(0)
        files[f"windows_{frames}"] = write_thinned(f"windows_{frames}", single, MASK_STRIDE)
        averaged = (single + one_pass(roi // 2)) * 0.5
        files[f"windows_{frames}_tta"] = write_thinned(f"windows_{frames}_tta", averaged, MASK_STRIDE)
    return files


def main() -> None:
    if any(".vr_network" in module for module in sys.modules):
        raise SystemExit("the VR network must not be imported")
    spec_utils.wav_resolution = RES_TYPE
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    signal = synth_signal(SIGNAL_LEN)
    params = {
        "source": "audio-separator 0.49.1 uvr_lib_v5/spec_utils.py, res_type polyphase",
        "sample_rate": SAMPLE_RATE,
        "signal": write_thinned("signal", signal, 1),
        "layouts": {name: record_layout(name, v51, signal) for name, v51 in LAYOUTS},
        "merge_mask": "0.5 + 0.4 g, g = sin(0.37 row + 0.11 frame + channel)",
        "aggression": {"mask": "0.5 + 0.45 g", "split_row": SPLIT_ROW, "files": record_aggression()},
        "post_process": {
            "mask": "0.6 + 0.3 g inside the runs, 0.1 + 0.05 g outside",
            "threshold": POST_PROCESS_THRESHOLD,
            "runs": RUNS,
            "files": record_post_process(),
        },
        "windows": {
            "spectrogram": "g + i cos(0.23 row - 0.07 frame + 2 channel)",
            "network": "the window's middle frames times 0.5 + 0.4 g, frame counted from the first middle frame",
            "window": WINDOW,
            "offset": OFFSET,
            "files": record_windows(),
        },
    }
    (OUT_DIR / "params.json").write_text(json.dumps(params, indent=2) + "\n", newline="\n")
    total = sum(path.stat().st_size for path in OUT_DIR.iterdir())
    print(f"{OUT_DIR}: {total / 1024:.0f} KB")


if __name__ == "__main__":
    main()
