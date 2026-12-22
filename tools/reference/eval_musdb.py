"""Score the shipped binary on the MUSDB18-HQ test set (L5 D8, D9).

Runs `riff-stem separate` once per track on CUDA, scores vocals and instrumental (drums + bass + other) with `snr_db`
over the whole song, and writes `<out>/<model>/<precision>/scores.json`. A track with a `score.json` is skipped on a
rerun. The dataset is research-only: nothing from it leaves scratch. Run from the repo root through `scripts/gpu.sh`.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
import tomllib
from pathlib import Path

import numpy as np
import soundfile as sf

from metrics import snr_db
from paths import REPO, SCRATCH
from stage_hf import locate

DATASET = SCRATCH / "musdb18hq" / "test"
TEST_TRACKS = 50
CACHE = SCRATCH / "musdb-eval" / "cache"
BINARY = REPO / "target" / "release" / ("riff-stem.exe" if os.name == "nt" else "riff-stem")
INSTRUMENTS = ("drums", "bass", "other")
STEMS = ("vocals", "instrumental")


def link(src: str | Path, dest: str | Path) -> None:
    if os.path.exists(dest):
        return
    try:
        os.link(src, dest)
    except OSError:
        shutil.copy2(src, dest)


def seed_cache(model_id: str, precision: str) -> None:
    """Puts the model (checked by size and sha256) and any downloaded ORT and CUDA libraries in the eval cache."""
    with (REPO / "crates" / "riff-stem-runtime" / "registry" / "models.toml").open("rb") as f:
        models = {m["id"]: m for m in tomllib.load(f)["model"]}
    if model_id not in models:
        sys.exit(f"unknown model {model_id}, registry has {', '.join(models)}")
    entry = models[model_id]["files"].get(precision)
    if entry is None:
        sys.exit(f"{model_id} ships no {precision} file")
    source, problem = locate(model_id, entry)
    if source is None:
        sys.exit(problem)
    dest = CACHE / "models" / model_id
    dest.mkdir(parents=True, exist_ok=True)
    link(source, dest / entry["file"])
    for libraries in ("ort", "cuda"):
        src = SCRATCH / "cache" / libraries
        if src.is_dir():
            shutil.copytree(src, CACHE / libraries, copy_function=link, dirs_exist_ok=True)


def find_tracks(dataset: Path) -> list[Path]:
    tracks = sorted(p for p in dataset.iterdir() if p.is_dir()) if dataset.is_dir() else []
    if not tracks:
        sys.exit(f"no tracks in {dataset}")
    names = ("mixture", "vocals", *INSTRUMENTS)
    missing = [str(t / f"{n}.wav") for t in tracks for n in names if not (t / f"{n}.wav").is_file()]
    if missing:
        sys.exit("missing:\n" + "\n".join(missing))
    return tracks


def read(path: Path) -> np.ndarray:
    return sf.read(path, dtype="float32", always_2d=True)[0]


def separate(track: Path, out: Path, model_id: str, precision: str) -> dict[str, Path]:
    command = [str(BINARY), "--json", "separate", str(track / "mixture.wav"), "--out", str(out)]
    command += ["--preset", model_id, "--precision", precision, "--device", "cuda", "--force"]
    run = subprocess.run(
        command,
        env=os.environ | {"RIFF_STEM_CACHE": str(CACHE)},
        capture_output=True,
        encoding="utf-8",
        errors="replace",
    )
    report = json.loads(run.stdout) if run.stdout.strip() else {}
    result = (report.get("results") or [{}])[0]
    ran = (report.get("status"), result.get("device"), result.get("precision"))
    if run.returncode != 0 or ran != ("ok", "cuda", precision):
        log = f"{run.stdout}\n{run.stderr[-4000:]}"
        sys.exit(f"{track.name}: exit {run.returncode}, status/device/precision {ran}\n{log}")
    return {stem["name"]: Path(stem["path"]) for stem in result["stems"]}


def score(track: Path, stems: dict[str, Path]) -> dict[str, float | None]:
    """SDR per stem; `None` where the reference is silent (L1 D4)."""
    truths = {
        "vocals": read(track / "vocals.wav"),
        "instrumental": sum(read(track / f"{name}.wav") for name in INSTRUMENTS),
    }
    scores = {}
    for name, truth in truths.items():
        estimate = read(stems[name])
        if estimate.shape != truth.shape:
            sys.exit(f"{track.name}: {name} shape {estimate.shape}, reference {truth.shape}")
        scores[f"{name}_db"] = snr_db(truth, estimate) if np.any(truth) else None
    return scores


def summarise(tracks: dict[str, dict], key: str) -> dict[str, float | int]:
    values = [t[key] for t in tracks.values() if t[key] is not None]
    return {"median": float(np.median(values)), "mean": float(np.mean(values)), "tracks": len(values)}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--model", required=True, help="registry model id")
    parser.add_argument("--precision", required=True, choices=("fp32", "fp16"))
    parser.add_argument("--dataset", type=Path, default=DATASET, help="directory of track folders")
    parser.add_argument("--out", type=Path, default=SCRATCH / "musdb-eval")
    args = parser.parse_args()

    if not BINARY.is_file():
        sys.exit(f"missing {BINARY}: run cargo build --release -p riff-stem")
    tracks = find_tracks(args.dataset)
    if args.dataset == DATASET and len(tracks) != TEST_TRACKS:
        sys.exit(f"{DATASET}: {len(tracks)} tracks, expected {TEST_TRACKS}")
    seed_cache(args.model, args.precision)

    run_dir = args.out.resolve() / args.model / args.precision
    results = {}
    for index, track in enumerate(tracks, 1):
        out = run_dir / track.name
        done = out / "score.json"
        if done.is_file():
            results[track.name] = json.loads(done.read_text(encoding="utf-8"))
            state = "skipped"
        else:
            out.mkdir(parents=True, exist_ok=True)
            started = time.monotonic()
            stems = separate(track, out, args.model, args.precision)
            wall = round(time.monotonic() - started, 2)
            results[track.name] = score(track, stems) | {"wall_s": wall}
            part = done.with_suffix(".part")
            part.write_text(json.dumps(results[track.name]), encoding="utf-8")
            part.replace(done)
            state = f"{wall:.1f} s"
        values = " ".join(f"{s} {results[track.name][f'{s}_db']}" for s in STEMS)
        print(f"[{index}/{len(tracks)}] {args.model} {args.precision} {track.name}: {values} ({state})", flush=True)

    scores = {
        "model": args.model,
        "precision": args.precision,
        "device": "cuda",
        "dataset": str(args.dataset),
        **{f"{s}_db": summarise(results, f"{s}_db") for s in STEMS},
        "wall_s": round(sum(t["wall_s"] for t in results.values()), 2),
        "tracks": results,
    }
    (run_dir / "scores.json").write_text(json.dumps(scores, indent=2), encoding="utf-8")
    for stem in STEMS:
        summary = scores[f"{stem}_db"]
        print(f"{stem}: median {summary['median']:.3f} dB, mean {summary['mean']:.3f} dB, {summary['tracks']} tracks")
    print(f"wrote {run_dir / 'scores.json'} ({scores['wall_s']:.0f} s separating)")


if __name__ == "__main__":
    main()
