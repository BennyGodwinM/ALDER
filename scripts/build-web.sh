#!/usr/bin/env bash
# Builds the browser version of ALDER into $1/app (default site/app): the WebAssembly engine,
# the service worker that serves the app from it, and the vendored WASI shim.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-site}/app"
rustup target add wasm32-wasip1 >/dev/null 2>&1 || true
cargo build -p alder-web --target wasm32-wasip1 --profile web --locked
rm -rf "$out"
mkdir -p "$out"
cp target/wasm32-wasip1/web/alder-web.wasm "$out/"
cp web/sw.js web/runtime.js web/boot.js web/gust-worker.js "$out/"
cp web/boot.html "$out/index.html"
cp -r web/vendor "$out/vendor"
echo "built $out ($(du -sh "$out/alder-web.wasm" | cut -f1) wasm)"
