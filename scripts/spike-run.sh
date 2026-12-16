#!/usr/bin/env bash
# Loop 1 spike matrix (task 06). Prepares what is missing, then benchmarks every row on this machine.
#   bash scripts/spike-run.sh windows   CUDA fp32, CUDA fp16, DirectML fp32, CPU fp32
#   bash scripts/spike-run.sh linux     CUDA fp32, CUDA fp16, CPU fp32; appends the rows to docs/spike.md
# Reuses scratch/ outputs that already exist: eval clip, PyTorch reference, ONNX exports, CUDA libraries.
# Results: scratch/spike/<platform>/results.jsonl and results.md; one run directory per row.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[ -d "$HOME/.cargo/bin" ] && export PATH="$HOME/.cargo/bin:$PATH"

platform="${1:-}"
case "$platform" in
  windows) rows=("cuda fp32" "cuda fp16" "directml fp32" "cpu fp32") ;;
  linux) rows=("cuda fp32" "cuda fp16" "cpu fp32") ;;
  *) echo "usage: spike-run.sh windows|linux" >&2; exit 2 ;;
esac

py() { env -u PYTHONPATH uv run --project tools/reference python "$@"; }
gpu() { bash scripts/gpu.sh "$@"; }

bash scripts/gpu.sh --restore
uv sync --project tools/reference

[ -f scratch/eval/offsets.json ] || py tools/reference/eval_clip.py
[ -f scratch/ref/cpu/timing.json ] || py tools/reference/record.py --device cpu
[ -f scratch/ref/cuda/timing.json ] || gpu env -u PYTHONPATH uv run --project tools/reference python tools/reference/record.py --device cuda
[ -f scratch/models/mel-roformer-vocals.fp16.onnx ] || py tools/reference/export.py

# CUDA 13 libraries for ort's CUDA EP (D7); versions recorded in docs/spike.md.
if [ ! -d scratch/cuda-libs ]; then
  uv venv scratch/cuda-libs
  uv pip install --python scratch/cuda-libs \
    nvidia-cuda-runtime==13.5.76 nvidia-cublas==13.11.0.59 nvidia-cufft==12.5.0.65 nvidia-cudnn-cu13==9.29.0.40
fi

cargo build --release -p riff-stem-spike
spike=target/release/riff-stem-spike
out="scratch/spike/$platform"
mkdir -p "$out"
: >"$out/results.jsonl"

for row in "${rows[@]}"; do
  read -r device precision <<<"$row"
  echo "[spike-run] $platform $device $precision" >&2
  args=(--model "scratch/models/mel-roformer-vocals.$precision.onnx" --device "$device" --input scratch/eval/mix.wav
    --out "$out/$device-$precision" --reference scratch/ref/cuda --label "$platform $device $precision")
  # A failing row (e.g. a provider that cannot load) is reported and the matrix goes on.
  if [ "$device" = cpu ]; then
    "$spike" "${args[@]}" >>"$out/results.jsonl" || echo "[spike-run] row failed: $row" >&2
  else
    gpu "$spike" "${args[@]}" >>"$out/results.jsonl" || echo "[spike-run] row failed: $row" >&2
  fi
done

"$spike" report "$out/results.jsonl" >"$out/results.md"
cat "$out/results.md"
if [ "$platform" = linux ]; then
  { echo; echo "### Linux rows ($(date +%F))"; echo; cat "$out/results.md"; } >>docs/spike.md
fi
