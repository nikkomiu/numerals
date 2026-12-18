#!/usr/bin/env bash
# Build Numerals for the browser into packaging/web/dist (serve that folder with any static file
# server, e.g. `python3 -m http.server -d packaging/web/dist`).
#
# Needs the wasm target and the bindgen tool, whose version must match the wasm-bindgen crate in
# Cargo.lock:
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --version <version in Cargo.lock> --locked
#
# Usage: packaging/web/build.sh [--debug]
set -euo pipefail
cd "$(dirname "$0")/../.."

profile=release
flag=--release
if [[ "${1:-}" == "--debug" ]]; then profile=debug; flag=; fi

out=packaging/web/dist
cargo build -p numerals-web --target wasm32-unknown-unknown $flag
rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out/pkg" \
  "target/wasm32-unknown-unknown/$profile/numerals_web.wasm"
cp packaging/web/index.html "$out/"
echo "Built $out"
