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
# Optional size pass: set WASM_OPT to a wasm-opt binary (CI does; npm package binaryen).
if [ -n "${WASM_OPT:-}" ]; then
  "$WASM_OPT" -Os --enable-bulk-memory --enable-bulk-memory-opt --enable-nontrapping-float-to-int \
    --enable-sign-ext --enable-mutable-globals --enable-multivalue --enable-reference-types \
    --enable-call-indirect-overlong "$out/alder-web.wasm" -o "$out/alder-web.opt.wasm"
  mv "$out/alder-web.opt.wasm" "$out/alder-web.wasm"
fi
cp web/sw.js web/runtime.js web/boot.js web/gust-worker.js web/files.js web/nosw.js "$out/"
# The page for browsers without service workers: the app's own page and files, served as they are,
# with nosw.js answering its requests. (With a service worker these files come from the engine.)
cp -r crates/alder-ui/assets "$out/assets"
rm "$out/assets/index.html"
cp docs/brand/favicon/favicon.svg "$out/logo.svg"
sed -e 's/__ALDER_TOKEN__/web/' -e 's|<script src="assets/shell.js"></script>|<script src="nosw.js"></script>\n&|' \
  crates/alder-ui/assets/index.html > "$out/nosw.html"
grep -q 'nosw.js' "$out/nosw.html" || { echo "build-web: could not add nosw.js to the page" >&2; exit 1; }
cp web/boot.html "$out/index.html"
cp -r web/vendor "$out/vendor"
echo "built $out ($(du -sh "$out/alder-web.wasm" | cut -f1) wasm)"
