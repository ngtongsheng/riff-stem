#!/usr/bin/env bash
# Known security problems in the dependencies. Needs the network. This file belongs to the repo.
set -euo pipefail
cd "$(dirname "$0")/.."

need() {
  command -v "$1" >/dev/null 2>&1 && return
  echo "$1 is missing. Install it: $2" >&2
  exit 1
}

need pnpm "mise install"
(cd "app" && pnpm audit --audit-level high)

need cargo "https://rustup.rs"
need cargo-deny "cargo install cargo-deny --locked"
cargo deny check advisories
cargo deny --manifest-path app/src-tauri/Cargo.toml --config deny.toml check advisories
