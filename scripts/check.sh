#!/usr/bin/env bash
# Same checks locally and in CI (P25).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
if [ -d "$HOME/.cargo/bin" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
# Engine CPU tests load the base ONNX Runtime set from scratch/cache, fetched once (D12).
ORT_DYLIB_PATH="$(cargo run -q -p sstem-runtime --example ort-path)"
export ORT_DYLIB_PATH
cargo test --workspace
# The app builds on Windows only for now, and CI does not check it yet (D3).
if [ "${OS:-}" = Windows_NT ] && [ -z "${CI:-}" ]; then
  bash scripts/check-app.sh
fi
