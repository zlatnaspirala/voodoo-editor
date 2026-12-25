#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
: "${EMSDK:?EMSDK must point to an activated Emscripten SDK}"
: "${JOLT_PHYSICS_DIR:?JOLT_PHYSICS_DIR must point to the JoltPhysics source root}"

source "$EMSDK/emsdk_env.sh" >/dev/null
bridge_dir="$repo_root/crates/voodoo-physics/cpp"
bridge_source="$bridge_dir/joltc_bridge.cpp"
library_root="${JOLT_WASM_LIBRARY_DIR:-$JOLT_PHYSICS_DIR/Build/WASM_Distribution}"
archive="$(find "$library_root" -type f -name libJolt.a -print -quit)"
if [[ -z "$archive" ]]; then
  echo "libJolt.a not found under $library_root. Run web/build-jolt-wasm.ps1 or set JOLT_WASM_LIBRARY_DIR." >&2
  exit 1
fi

output_dir="$script_dir/physics-worker"
mkdir -p "$output_dir"
em++ -O3 -std=c++17 \
  -DJPH_CROSS_PLATFORM_DETERMINISTIC \
  -DJPH_DISABLE_CUSTOM_ALLOCATOR \
  -I "$JOLT_PHYSICS_DIR" -I "$bridge_dir" \
  "$bridge_source" "$archive" \
  -o "$output_dir/jolt-physics-worker.mjs" \
  -sMODULARIZE=1 -sEXPORT_ES6=1 \
  -sEXPORT_NAME=createJoltPhysicsModule \
  -sENVIRONMENT=worker -sFILESYSTEM=0 \
  -sALLOW_MEMORY_GROWTH=1 \
  -sINITIAL_MEMORY=134217728 \
  -sMAXIMUM_MEMORY=2147483648 \
  -sSTACK_SIZE=1048576 \
  -sEXPORTED_FUNCTIONS="['_malloc','_free','_voodoo_jolt_create','_voodoo_jolt_destroy','_voodoo_jolt_character_create','_voodoo_jolt_character_destroy','_voodoo_jolt_character_set_position','_voodoo_jolt_character_move','_voodoo_jolt_remove_body','_voodoo_jolt_add_box','_voodoo_jolt_add_sphere','_voodoo_jolt_add_convex_hull','_voodoo_jolt_add_mesh','_voodoo_jolt_apply_impulse','_voodoo_jolt_move_kinematic','_voodoo_jolt_set_motion_type','_voodoo_jolt_get_body_velocities','_voodoo_jolt_set_body_velocities','_voodoo_jolt_step','_voodoo_jolt_read_transforms','_voodoo_jolt_poll_collisions']" \
  -sEXPORTED_RUNTIME_METHODS="['cwrap']"

test -s "$output_dir/jolt-physics-worker.mjs"
test -s "$output_dir/jolt-physics-worker.wasm"
echo "[PhysicsWorker] SUCCESS: $output_dir/jolt-physics-worker.mjs"
echo "[PhysicsWorker] SUCCESS: $output_dir/jolt-physics-worker.wasm"
