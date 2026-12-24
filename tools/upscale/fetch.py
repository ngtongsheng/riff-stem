"""Apollo's code and weights at the pins of D2, into scratch (D3: never into this repo). A rerun does nothing."""

import hashlib
import subprocess
import sys

from huggingface_hub import hf_hub_download

from paths import APOLLO, WEIGHTS

CODE_URL = "https://github.com/JusperLee/Apollo"
CODE_COMMIT = "e84bcacc59d5455f05d86a5c97dd4aeb3c14dbb6"
WEIGHTS_REPO = "JusperLee/Apollo"
WEIGHTS_REVISION = "c68bd80fdd9c0d93d2f4a833cb154624f660a561"
WEIGHTS_BYTES = 66_541_845
WEIGHTS_SHA256 = "99d9af7f1ff20e63c393035513a655392818d66b4d7fc23d658175c1f15e8d76"


def git(*arguments: object) -> str:
    command = ["git", *map(str, arguments)]
    return subprocess.run(command, check=True, stdout=subprocess.PIPE, text=True).stdout.strip()


def fetch_code() -> None:
    if not APOLLO.exists():
        git("clone", "--quiet", CODE_URL, APOLLO)
        git("-C", APOLLO, "checkout", "--quiet", "--detach", CODE_COMMIT)
    head = git("-C", APOLLO, "rev-parse", "HEAD")
    changed = git("-C", APOLLO, "status", "--porcelain", "--untracked-files=no")
    if head != CODE_COMMIT or changed:
        sys.exit(f"{APOLLO}: at {head}, changed files {changed!r}; expected a clean {CODE_COMMIT}")


def fetch_weights() -> None:
    if not WEIGHTS.exists():
        hf_hub_download(WEIGHTS_REPO, WEIGHTS.name, revision=WEIGHTS_REVISION, local_dir=WEIGHTS.parent)
    size = WEIGHTS.stat().st_size
    with WEIGHTS.open("rb") as file:
        sha256 = hashlib.file_digest(file, "sha256").hexdigest()
    if size != WEIGHTS_BYTES or sha256 != WEIGHTS_SHA256:
        sys.exit(f"{WEIGHTS}: {size} bytes, sha256 {sha256}; expected {WEIGHTS_BYTES} bytes, {WEIGHTS_SHA256}")


def main() -> None:
    fetch_code()
    print(f"code    {CODE_COMMIT}  {APOLLO}")
    fetch_weights()
    print(f"weights {WEIGHTS_SHA256}  {WEIGHTS}")


if __name__ == "__main__":
    main()
