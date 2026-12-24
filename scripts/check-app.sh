#!/usr/bin/env bash
# Checks for the desktop app in app/. It builds on Windows only for now (D3): check.sh calls this there, locally and in
# the Windows CI job, which needs Node and pnpm for it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
if [ -d "$HOME/.cargo/bin" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi
cargo fmt --manifest-path app/src-tauri/Cargo.toml --check
pnpm --dir app install --frozen-lockfile
pnpm --dir app check
pnpm --dir app check:design
pnpm --dir app typecheck
pnpm --dir app test
# Before the Rust checks: `tauri::generate_context!` embeds app/dist.
pnpm --dir app build
cargo clippy --manifest-path app/src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path app/src-tauri/Cargo.toml --locked
