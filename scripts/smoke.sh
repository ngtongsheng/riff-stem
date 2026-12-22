#!/usr/bin/env bash
# End-to-end check of the shipped CLI on this machine; prints one row for docs/smoke-test.md.
#   bash scripts/smoke.sh <windows|linux|macos> [audio file]
# Runs under git-bash, Linux bash and macOS bash 3.2; needs no jq, Python or dataset.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
URL="https://www.youtube.com/watch?v=jNQXAC9IVRw" # "Me at the zoo", 19 s, CC BY 3.0
MIN_SNR_DB=40

usage() {
  echo "usage: smoke.sh <windows|linux|macos> [audio file]  (default: \$RIFF_STEM_SCRATCH/eval/mix.wav)" >&2
  exit 2
}

[ $# -ge 1 ] && [ $# -le 2 ] || usage
platform=$1
case "$platform" in
  windows | linux) expected=cuda ;;
  macos) expected=coreml ;;
  *) usage ;;
esac
scratch="${RIFF_STEM_SCRATCH:-$ROOT/scratch}"
audio="${2:-$scratch/eval/mix.wav}"
[ -f "$audio" ] || usage
case "$audio" in
  /* | [A-Za-z]:*) ;;
  *) audio="$PWD/$audio" ;;
esac

[ -d "$HOME/.cargo/bin" ] && export PATH="$HOME/.cargo/bin:$PATH"
cd "$ROOT" || exit 1

# Build, then run the whole script again under one gpu.sh hold, so a local model server stops and restarts once.
if [ -z "${SMOKE_HELD:-}" ]; then
  cargo build --release -p riff-stem -p riff-stem-core --bin riff-stem --example stem-snr || exit 1
  SMOKE_HELD=1 exec bash scripts/gpu.sh bash scripts/smoke.sh "$platform" "$audio"
fi

target="${CARGO_TARGET_DIR:-$ROOT/target}/release"
bin="$target/riff-stem"
snr="$target/examples/stem-snr"

work="$(mktemp -d "${TMPDIR:-/tmp}/riff-smoke.XXXXXX")" || exit 1
trap 'rm -rf "$work"' EXIT
[ "$platform" = windows ] && work_native="$(cygpath -m "$work")" || work_native="$work"

# Model URLs may not be public yet, so Windows links the dev cache in; the CLI still verifies each model's sha256.
seed_cache() {
  local dir
  for dir in models ort cuda tools; do
    [ -d "$scratch/cache/$dir" ] || continue
    cp -al "$scratch/cache/$dir" "$1/$dir" 2>/dev/null ||
      { rm -rf "${1:?}/$dir" && cp -R "$scratch/cache/$dir" "$1/$dir"; }
  done
}

if [ -z "${RIFF_STEM_CACHE:-}" ]; then
  export RIFF_STEM_CACHE="$work_native/cache"
  mkdir -p "$work/cache"
  [ "$platform" = windows ] && seed_cache "$work/cache"
fi
# The shipped CLI finds its own ONNX Runtime.
unset ORT_DYLIB_PATH

# A plain name, so stem paths are known and a path with glob characters is not expanded.
input="$work_native/mix"
case "${audio##*/}" in
  *.*) input="$input.${audio##*.}" ;;
esac
cp "$audio" "$input" || exit 1

failures=""
pass() { echo "pass  $1"; }
fail() {
  echo "FAIL  $1: $2"
  failures="${failures:+$failures, }$1"
}

# Runs the CLI: stdout and stderr land in $work, sets $code and $seconds.
riff() {
  local TIMEFORMAT='%1R'
  { time "$bin" --json "$@" >"$work/stdout" 2>"$work/stderr"; code=$?; } 2>"$work/time"
  seconds="$(cat "$work/time")"
}

# The string value of a JSON field in the last stdout.
field() { sed -n "s/.*\"$1\":\"\([^\"]*\)\".*/\1/p" "$work/stdout" | head -n 1; }

output() { echo "exit $code; $(tail -n 3 "$work/stderr") $(cat "$work/stdout")"; }

# separate <check> <device> <extension> <out dir> <args...>: exit 0 on <device> with no fallback and both stems.
separate() {
  local check=$1 device=$2 extension=$3 out=$4 got stem
  shift 4
  riff separate "$@" --out "$out"
  if [ "$code" -ne 0 ]; then
    fail "$check" "$(output)"
    return
  fi
  got="$(field device)"
  if [ "$got" != "$device" ] || grep -q '"event":"fallback"' "$work/stderr"; then
    fail "$check" "expected $device, got ${got:-none}; $(grep '"event":"fallback"' "$work/stderr")"
    return
  fi
  for stem in vocals instrumental; do
    set -- "$out"/*".$stem.$extension"
    if [ ! -s "$1" ]; then
      fail "$check" "no $stem.$extension in $out"
      return
    fi
  done
  pass "$check ($got, ${seconds} s)"
}

riff doctor
auto="$(field auto)"
gpu="$(field name)"
if [ "$code" -eq 0 ] && [ "$auto" = "$expected" ]; then
  pass "doctor (auto = $auto)"
else
  fail doctor "expected auto = $expected; $(output)"
fi

separate best-auto "$expected" wav "$work_native/auto" "$input"
device="$(field device)"

riff separate "$input" --out "$work_native/auto"
if [ "$code" -eq 0 ] && grep -q '"cached":true' "$work/stdout"; then
  pass cached
else
  fail cached "$(output)"
fi

separate best-cpu cpu wav "$work_native/cpu" "$input" --device cpu

snr_values=""
for stem in vocals instrumental; do
  if value="$("$snr" "$work_native/cpu/mix.$stem.wav" "$work_native/auto/mix.$stem.wav" "$MIN_SNR_DB" 2>"$work/stderr")"; then
    pass "snr-$stem ($value dB)"
  else
    fail "snr-$stem" "$(cat "$work/stderr")"
  fi
  snr_values="${snr_values:+$snr_values / }${value:-n/a}"
done

separate fast-auto "$expected" wav "$work_native/fast" "$input" --preset fast

# Timed for the row: the first `best` run on auto with every download already done.
separate flac "$expected" flac "$work_native/flac" "$input" --format flac
best_seconds="$seconds"

separate url "$expected" wav "$work_native/url" "$URL"

riff separate "$work_native/missing.wav" --out "$work_native/missing"
if [ "$code" -eq 2 ]; then
  pass "missing-file (exit 2)"
else
  fail missing-file "$(output)"
fi

case "$platform" in
  windows) os="Windows $(uname -s | sed 's/.*NT-//')" ;;
  linux) os="$(. /etc/os-release 2>/dev/null; echo "${PRETTY_NAME:-Linux}") $(uname -r)" ;;
  macos)
    os="macOS $(sw_vers -productVersion)"
    gpu="${gpu:-$(sysctl -n machdep.cpu.brand_string)}"
    ;;
esac
# "+" marks a build with uncommitted source changes.
commit="$(git rev-parse --short HEAD)"
[ -z "$(git status --porcelain -- Cargo.toml Cargo.lock crates scripts)" ] || commit="$commit+"

echo
echo "| $(date +%Y-%m-%d) | $platform | $os | ${gpu:-none} | $commit | ${device:-none} | $best_seconds | $snr_values | ${failures:-none} |"
[ -z "$failures" ]
