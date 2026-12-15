#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -p voodoo-editor --bin voodoo-editor-app --release \
  --target wasm32-unknown-emscripten --target-dir target/web-editor \
  --config .cargo/config-web-editor.toml
stage="packages/web-editor"
mkdir -p "$stage"
find target/web-editor/wasm32-unknown-emscripten/release -maxdepth 1 -type f \
  \( -name 'voodoo-editor-app.js' -o -name 'voodoo-editor-app.wasm' -o -name 'voodoo-editor-app.data' \) \
  -exec cp {} "$stage/" \;
cp web/shell-editor.html "$stage/shell.html"
