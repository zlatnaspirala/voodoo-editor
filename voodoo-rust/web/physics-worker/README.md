# HTML5 physics worker

The worker runtime is built separately from the main Web Runtime. It owns its
own single-threaded Jolt WebAssembly module and Jolt world. It does not use
Emscripten pthreads, SharedArrayBuffer, or cross-origin isolation.

## Build

First build the deterministic Jolt WebAssembly static archive:

```powershell
$env:JOLT_PHYSICS_DIR = "F:\path\to\JoltPhysics"
web/build-jolt-wasm.ps1
```

Then link the dedicated worker module:

```powershell
$env:EMSDK = "F:\path\to\emsdk"
$env:JOLT_PHYSICS_DIR = "F:\path\to\JoltPhysics"
web/build-physics-worker.ps1
```

On an activated Emscripten shell, the equivalent helper is
`web/build-physics-worker.sh`. Set `JOLT_WASM_LIBRARY_DIR` if the static
archive is not under `JOLT_PHYSICS_DIR/Build/WASM_Distribution`.

To package the worker artifacts as part of the HTML5 runtime build, set
`VOODOO_WEB_JOLT=1` and `VOODOO_WEB_PHYSICS_WORKER=1` before running
`web/build-runtime.ps1` or `web/build-runtime.sh`. Worker packaging requires
the Jolt-enabled build and enables the worker backend in the standalone runtime.

A successful worker build produces:

- `web/physics-worker/worker.mjs` (worker bootstrap source)
- `web/physics-worker/jolt-physics-worker.mjs` (generated Emscripten module)
- `web/physics-worker/jolt-physics-worker.wasm` (Jolt WebAssembly binary)

The generated module and WASM are build outputs and should not be committed. When packaged, open `packages/web/physics-worker/smoke-test.html` through the same local HTTP server as the runtime to exercise worker startup, a falling dynamic box, transform snapshots, collision events, and shutdown before runtime integration.

## Tests

Run the protocol/host unit tests from the repository root:

```sh
node --test web/physics-worker/protocol.test.mjs
```

For the Jolt integration smoke test, build and package with both worker/Jolt flags, serve `packages/web` over HTTP, then open `/physics-worker/smoke-test.html`. It must report successful initialization, a dynamic box settling on the static ground, at least one collision event, and clean shutdown. The smoke test requires the generated WASM files and cannot run from a plain file:// URL.

## Worker ownership and command payloads

The worker imports the generated module, creates one Jolt world after receiving
`init`, and destroys that world on `shutdown`. No Jolt pointer crosses the
worker boundary. Stable entity keys are mapped to Jolt body IDs inside the
worker.

`create_body` payload:

```js
{
  entityKey: "scene:entity:stable-key",
  shape: { type: "box", halfExtents: [0.5, 0.5, 0.5] },
  motionType: 2, // 0 static, 1 kinematic, 2 dynamic
  mass: 1,
  transform: { position: [0, 2, 0], rotation: [0, 0, 0, 1] }
}
```

Supported shape types are `box`, `sphere`, `convex_hull`, and
`triangle_mesh`. Geometry arrays are validated and bounded before copying
into WASM memory. Mesh indices must describe complete triangles and remain
inside the vertex array.

Other commands use `entityKey` plus their corresponding vectors:

- `remove_body`: `{ entityKey }`
- `set_kinematic_target`: `{ entityKey, position, rotation, elapsedSeconds }`
- `apply_impulse`: `{ entityKey, impulse }`
- `set_motion_type`: `{ entityKey, motionType }`
- `replace_body`: the full `create_body` payload; replaces an existing collider and preserves dynamic linear/angular velocity
- `character_create`: `{ position, radius, halfHeight }`
- `character_teleport`: `{ position }`
- `character_move`: `{ velocity, elapsedSeconds }`
- `character_destroy`: `{}`
- `step`: `{ elapsedSeconds }`

The worker uses a 1/60 second fixed timestep and at most four substeps per
request. The `batch` command preserves operation order and accepts at most 256
subcommands; frame batches place kinematic targets and character movement
before the step. Step replies are accompanied by a batched snapshot of body
transforms and collision events.

## Runtime integration (Stage 4)

The HTML5 runtime now loads 'bridge.mjs' from its shell when built with the
'web-physics-worker' Cargo feature. The Editor's **Run in webworker** package
option enables this feature and requires Web Jolt. The main-thread WASM build
keeps the deterministic fallback as a standby; it does not instantiate a
second Jolt world. The separately linked Jolt module is owned by the worker.

The runtime registers saved colliders with stable scene-slot entity keys,
batches kinematic targets and character movement before each step, applies
dynamic transform snapshots to the scene, and routes collision pairs through
the existing Visual Script 'OnCollision' dispatch. Impulses, body motion changes, and scale-triggered collider replacement (with velocity preservation) are forwarded to the worker. Worker startup/runtime failure is logged
and switches simulation back to the deterministic fallback.

CI runs protocol/host tests, compiles the worker-enabled Emscripten runtime,
and runs the direct-host and batched-bridge smoke test in headless Chromium.
The full packaged-scene acceptance gates in 'docs/html5-physics-worker.md'
remain mandatory before describing the feature as production-verified.
