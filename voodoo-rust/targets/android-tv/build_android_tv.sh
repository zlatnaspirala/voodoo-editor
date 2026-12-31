#!/usr/bin/env bash
set -euo pipefail

# Low-level helper for the standalone Android TV Runtime native library.
# The Editor's Android TV Package action is the complete path: it also stages
# the currently open project/assets and assembles the dedicated Leanback APK.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MODE="${1:-native}"
OUTPUT="$ROOT/packages/android-tv-runtime/jniLibs"

if [ "$MODE" != "native" ]; then
  echo "Usage: $0 [native]" >&2
  echo "Use the Voodoo Editor Android TV Package action to build a complete APK." >&2
  exit 2
fi

echo "==> Building standalone Android TV Runtime native library (arm64-v8a)..."
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a -o "$OUTPUT" build \
  -p voodoo-runtime --lib --release --features android-standalone

test -f "$OUTPUT/arm64-v8a/libvoodoo_runtime.so"
echo "Native library ready: $OUTPUT/arm64-v8a/libvoodoo_runtime.so"
echo "Next: use the Editor's Android TV Package action to stage the open project and assemble the APK."
