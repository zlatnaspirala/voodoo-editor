#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p voodoo-runtime --bin voodoo-runtime-web --profile wasm-release \
  --target wasm32-unknown-emscripten --target-dir target/web-runtime \
  --config .cargo/config-web-runtime.toml
stage="packages/web"
mkdir -p "$stage"
find target/web-runtime/wasm32-unknown-emscripten/wasm-release -maxdepth 1 -type f \
  \( -name 'voodoo-runtime-web.js' -o -name 'voodoo_runtime_web.wasm' -o -name 'voodoo_runtime_web.data' \) \
  -exec cp {} "$stage/" \;
cp web/shell-runtime.html "$stage/shell.html"
cp web/.htaccess "$stage/.htaccess"
