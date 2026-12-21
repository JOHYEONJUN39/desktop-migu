#!/bin/sh
# Astro serves the same WebAssembly module in development and production.
set -eu
cd "$(dirname "$0")/.."
. ./tools/release-env.sh

cargo build --manifest-path web/Cargo.toml --release --locked --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir web/public/pet \
  "${CARGO_TARGET_DIR:-web/target}/wasm32-unknown-unknown/release/migu_web.wasm"
cp LICENSE CREDITS.md web/public/pet/
