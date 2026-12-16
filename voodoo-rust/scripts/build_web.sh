#!/usr/bin/env bash
set -euo pipefail

# Build Voodoo Rust for WebAssembly with the Emscripten SDK activated locally.
WORKSPACE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
EMSDK="${EMSDK:-$HOME/emsdk}"

if [[ ! -f "$EMSDK/emsdk_env.sh" ]]; then
  echo "[ERROR] Emscripten SDK not found at: $EMSDK" >&2
  echo "Run ./scripts/install_all.sh --all or set EMSDK to your SDK root." >&2
  exit 1
fi

# shellcheck disable=SC1091
source "$EMSDK/emsdk_env.sh"
export PATH="$EMSDK/upstream/emscripten:$EMSDK/upstream/bin:$PATH"

for tool in emcc em++ llvm-ar; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "[ERROR] Required Emscripten tool '$tool' is missing. Repair the SDK installation." >&2
    exit 1
  fi
done

export CC_wasm32_unknown_emscripten="$(command -v emcc)"
export CXX_wasm32_unknown_emscripten="$(command -v em++)"
if command -v emar >/dev/null 2>&1; then
  export AR_wasm32_unknown_emscripten="$(command -v emar)"
else
  # Recent SDK layouts may expose LLVM's archiver without an emar wrapper.
  export AR_wasm32_unknown_emscripten="$(command -v llvm-ar)"
fi

rustup target add wasm32-unknown-emscripten
cd "$WORKSPACE"
cargo build -p voodoo-editor --release --target wasm32-unknown-emscripten --profile wasm-release "$@"
