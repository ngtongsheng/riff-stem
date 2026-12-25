#!/usr/bin/env bash
# Builds the desktop app and opens it once: passes when its window shows the main screen. It loads no model and does not
# use the graphics card. Windows only, as the app builds there only.
#   bash scripts/smoke-app.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

if [ "${OS:-}" != Windows_NT ]; then
  echo "skipped: the app builds on Windows only"
  exit 0
fi
if [ -d "$HOME/.cargo/bin" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
# The app gets an empty cache and no settings, so the user's own stay untouched.
SSTEM_CACHE="$(cygpath -w "$work/cache")"
SSTEM_CONFIG="$(cygpath -w "$work/config")"
export SSTEM_CACHE SSTEM_CONFIG

pnpm --dir app install --frozen-lockfile
pnpm --dir app tauri build --no-bundle
# Its main screen says "No songs yet" once the app has answered.
node app/scripts/smoke-window.mjs "${CARGO_TARGET_DIR:-app/src-tauri/target}/release/stem-app.exe" "No songs yet"
