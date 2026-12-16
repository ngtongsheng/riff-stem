#!/usr/bin/env bash
# Run a GPU command with the local AI stack stopped (Windows only), then restore the stack.
#   bash scripts/gpu.sh <command...>   stop stack, run, restart (even on failure or kill signals)
#   bash scripts/gpu.sh --restore       restart a stack left down by a killed run; idempotent
# Several callers (nested or parallel) share one stop/restart through scratch/gpu.lock/holders/<pid>.
# Elsewhere it only prepares library paths and execs the command.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCRATCH="$ROOT/scratch"
LOCK="$SCRATCH/gpu.lock"
MUTEX="$SCRATCH/gpu.mutex"
AI_SCRIPTS='C:\Users\PC\Projects\ai-setup\scripts'

say() { echo "[gpu.sh] $*" >&2; }

# Managed CUDA libraries (D7): every bin/lib dir under scratch/cuda-libs (the CUDA 13 Windows wheels nest bin/x86_64).
cuda_lib_dirs() {
  [ -d "$SCRATCH/cuda-libs" ] || return 0
  find "$SCRATCH/cuda-libs" -type d \( -iname bin -o -iname lib -o -iname x86_64 \) 2>/dev/null
}

add_cuda_libs() {
  local dirs dir joined=""
  dirs="$(cuda_lib_dirs)"
  [ -n "$dirs" ] || return 0
  while IFS= read -r dir; do joined="$joined:$dir"; done <<<"$dirs"
  joined="${joined#:}"
  case "$(uname -s)" in
    MINGW* | MSYS*) export PATH="$joined:$PATH" ;;
    Linux) export LD_LIBRARY_PATH="$joined${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ;;
  esac
}

case "$(uname -s)" in
  MINGW* | MSYS*) ;;
  *)
    [ "${1:-}" = "--restore" ] && exit 0
    [ $# -gt 0 ] || { say "usage: gpu.sh <command...> | --restore"; exit 2; }
    add_cuda_libs
    exec "$@"
    ;;
esac

# ---- Windows from here ----

proc_running() { tasklist //fi "imagename eq $1" //nh 2>/dev/null | grep -qi "$1"; }

# Prints the bootstrap.bat argument that brings the running stack back: "default" (no arg), "bonsai", or "none".
detect_stack() {
  if proc_running basalt.exe; then echo default
  elif proc_running llama-server.exe; then echo bonsai
  else echo none
  fi
}

stop_stack() {
  say "stopping local AI stack to free VRAM"
  taskkill //f //im llama-server.exe >/dev/null 2>&1
  taskkill //f //t //im basalt.exe >/dev/null 2>&1
  local i
  for i in $(seq 1 20); do # wait for the port and VRAM to be released
    proc_running basalt.exe || proc_running llama-server.exe || return 0
    sleep 0.5
  done
}

start_stack() {
  local stack="$1" arg=""
  [ "$stack" = none ] && return 0
  [ "$stack" = bonsai ] && arg="bonsai"
  say "restarting local AI stack ($stack)"
  # shellcheck disable=SC2086
  timeout 120 cmd //c "$AI_SCRIPTS\\bootstrap.bat" $arg >/dev/null 2>&1 || say "bootstrap.bat failed or timed out"
  local i
  for i in $(seq 1 12); do # bootstrap returns before the model server listens; bounded at 60 s
    if timeout 10 cmd //c "$AI_SCRIPTS\\health-check.bat" >/dev/null 2>&1; then
      say "local AI stack healthy"
      return 0
    fi
    sleep 5
  done
  say "WARNING: health-check still failing after 60 s; stack may still be loading"
}

# Short critical section around lock-state changes. A dead owner pid marks it stale.
mutex_enter() {
  local i owner
  for i in $(seq 1 1500); do
    if mkdir "$MUTEX" 2>/dev/null; then
      echo $$ >"$MUTEX/pid"
      return 0
    fi
    owner="$(cat "$MUTEX/pid" 2>/dev/null || true)"
    if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then
      rm -rf "$MUTEX"
      continue
    fi
    sleep 0.2
  done
  say "gave up waiting for $MUTEX"
  return 1
}
mutex_leave() { rm -rf "$MUTEX"; }

prune_dead_holders() {
  local f
  for f in "$LOCK"/holders/*; do
    [ -e "$f" ] || continue
    kill -0 "$(basename "$f")" 2>/dev/null || rm -f "$f"
  done
}

live_holders() { ls "$LOCK/holders" 2>/dev/null | wc -l; }

# Restart the recorded stack and drop the lock once nobody holds it. Caller holds the mutex.
restore_if_unheld() {
  [ -d "$LOCK" ] || return 0
  prune_dead_holders
  [ "$(live_holders)" -eq 0 ] || return 0
  start_stack "$(cat "$LOCK/stack" 2>/dev/null || echo none)"
  rm -rf "$LOCK"
}

mkdir -p "$SCRATCH"

if [ "${1:-}" = "--restore" ]; then
  mutex_enter || exit 1
  restore_if_unheld
  mutex_leave
  exit 0
fi

[ $# -gt 0 ] || { say "usage: gpu.sh <command...> | --restore"; exit 2; }

HELD=0
release() {
  [ "$HELD" -eq 1 ] || return 0
  HELD=0
  mutex_enter || return 0
  rm -f "$LOCK/holders/$$"
  restore_if_unheld
  mutex_leave
}
trap release EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

mutex_enter || exit 1
if [ -d "$LOCK" ]; then
  prune_dead_holders # a stale lock (killed run) keeps its recorded stack; the stack is already down
else
  mkdir -p "$LOCK/holders"
  detect_stack >"$LOCK/stack"
  if [ "$(cat "$LOCK/stack")" = none ]; then
    say "local AI stack not running; it will not be started afterwards"
  else
    stop_stack
  fi
fi
mkdir -p "$LOCK/holders"
echo $$ >"$LOCK/holders/$$"
HELD=1
mutex_leave

add_cuda_libs
"$@"
exit $?
