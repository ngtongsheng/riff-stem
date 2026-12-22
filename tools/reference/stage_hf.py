"""Stage the registry's model files for the owner's `hf upload` (L5 D10).

Writes `<scratch>/hf-upload/`: every `[model.files.*]` of `crates/riff-stem-runtime/registry/models.toml`, checked
against its size and sha256, plus the model card as `README.md`. Nothing is staged unless every file passes.
"""

import hashlib
import os
import shutil
import sys
import tomllib
from pathlib import Path

from paths import REPO, SCRATCH

OUT = SCRATCH / "hf-upload"
CARD = Path(__file__).with_name("hf-model-card.md")


def locate(model_id: str, entry: dict) -> tuple[Path | None, str]:
    """First candidate that matches the registry entry, else why none does."""
    name = entry["file"]
    candidates = [SCRATCH / "models" / name, SCRATCH / "cache" / "models" / model_id / name]
    problems = []
    for path in candidates:
        if not path.is_file():
            continue
        size = path.stat().st_size
        if size != entry["size"]:
            problems.append(f"{path}: size {size}, registry says {entry['size']}")
            continue
        with path.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        if digest != entry["sha256"]:
            problems.append(f"{path}: sha256 {digest}, registry says {entry['sha256']}")
            continue
        return path, ""
    if not problems:
        problems.append(f"{name}: missing, looked in " + ", ".join(str(p.parent) for p in candidates))
    return None, "\n".join(problems)


def main() -> None:
    with (REPO / "crates" / "riff-stem-runtime" / "registry" / "models.toml").open("rb") as f:
        models = tomllib.load(f)["model"]

    found: dict[str, Path] = {}
    failures = []
    for model in models:
        for entry in model["files"].values():
            path, problem = locate(model["id"], entry)
            if path is None:
                failures.append(problem)
            else:
                found[entry["file"]] = path

    OUT.mkdir(parents=True, exist_ok=True)
    # The owner uploads the whole folder, so anything else in it would be published.
    expected = found.keys() | {"README.md"}
    if not failures:
        failures = [f"{p}: not a registry file, remove it" for p in OUT.iterdir() if p.name not in expected]
    if failures:
        sys.exit("\n".join(failures))

    for name, src in found.items():
        dest = OUT / name
        dest.unlink(missing_ok=True)
        try:
            os.link(src, dest)
        except OSError:
            shutil.copy2(src, dest)
    shutil.copyfile(CARD, OUT / "README.md")

    total = sum(p.stat().st_size for p in OUT.iterdir())
    for p in sorted(OUT.iterdir()):
        print(f"{p.stat().st_size:>11,}  {p.name}")
    print(f"{total:>11,}  total ({total / 2**30:.2f} GiB) in {OUT}")


if __name__ == "__main__":
    main()
