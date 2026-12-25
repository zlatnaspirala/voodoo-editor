# HTML5 Physics Worker

Status: **Stage 4 runtime integration implemented — browser acceptance tests pending**

This document tracks the staged work to move the HTML5 runtime's Jolt Physics simulation off the browser main thread. The feature must be opt-in and must not change native Windows physics or the default HTML5 runtime until the worker path is complete and tested.

## Goals

- Keep rendering, input, audio, UI, and the Visual Script VM on the browser main thread initially.
- Run one authoritative Jolt physics world in a dedicated browser WebWorker.
- Preserve the existing `PhysicsWorld` behavior and the public physics-facing API where practical.
- Synchronize body transforms and collision events in batches.
- Use a fixed simulation timestep and bounded catch-up work.
- Keep the current non-worker HTML5 path as a fallback.
- Keep native Windows Jolt builds and their existing CPU compatibility settings unchanged.

## Current repository facts

- `voodoo-physics` already has a Jolt C++ bridge and an Emscripten target path selected by `jolt-cpp`.
- `web/build-jolt-wasm.ps1` builds a deterministic, non-SIMD Jolt static library for WebAssembly. It currently builds a conventional static archive; it does not create a dedicated browser-worker runtime.
- `PhysicsWorld` owns a raw Jolt world pointer and currently steps Jolt and writes dynamic-body transforms directly into the main-thread `TransformPool`.
- `PhysicsWorld::step_and_sync_into` already uses a 1/60 second fixed step with a maximum of four substeps per call. Worker mode must preserve this behavior or document a deliberate, tested change.
- The current Emscripten runtime configuration is in `.cargo/config-web-runtime.toml`. It is a single runtime build configuration and does not currently enable pthreads.
- The previous HTML5 Jolt build attempt failed because `libJolt.a` was not present at the configured location. The existing build script is the starting point for validating and producing that archive.

## Architecture decision

### First implementation: dedicated worker, single-threaded Jolt

The first worker milestone is **one dedicated WebWorker that owns one Jolt instance**. This is distinct from enabling Emscripten pthreads:

- A dedicated worker moves physics work to a separate browser execution context.
- Emscripten pthreads enable additional threads inside a pthread-enabled WebAssembly module and require cross-origin isolation in normal browser deployments.
- Do not enable pthreads or require SharedArrayBuffer for the first dedicated-worker milestone.

The worker must be the sole owner of its Jolt world. Do not create a second authoritative world on the main thread, and do not attempt to transfer a live C++/WASM pointer between browser threads.

### Thread responsibilities

**Main thread**
- Owns the scene, ECS, `TransformPool`, renderer, input, audio, and Visual Script VM.
- Sends physics commands to the worker.
- Applies returned transform snapshots to scene entities.
- Dispatches returned collision events to the existing runtime/VM event path.
- Handles worker startup failure, runtime errors, shutdown, and fallback selection.

**Physics worker**
- Loads and initializes its own Jolt WASM module and world.
- Owns body creation/removal, character-controller operations, impulses, kinematic targets, simulation, and collision polling.
- Advances simulation at a fixed timestep with bounded catch-up.
- Returns compact batches of body transforms, character state, and collision events.
- Never accesses renderer or main-thread ECS objects.

## Worker protocol requirements

Define and version a typed protocol before wiring runtime systems to it. At minimum it needs:

- `Init`: gravity, protocol version, and initialization options.
- `Ready` / `InitFailed`: explicit startup result and diagnostic.
- `CreateBody` / `BodyCreated`: stable runtime entity key, shape data, motion type, mass, restitution, and initial transform.
- `RemoveBody`: stable runtime entity key.
- `SetKinematicTarget`: entity key, transform, and timestep.
- `ApplyImpulse`: entity key and impulse.
- Character create, destroy, teleport, and move commands, with a returned resolved character state.
- `Step`: elapsed time or a bounded number of fixed ticks.
- `Snapshot`: sequence number, body transforms, character state, and collision events.
- `Shutdown` / `Stopped`.

Protocol rules:

1. Use stable runtime entity keys, not Rust pointers, ECS addresses, or transient Jolt body IDs as cross-thread identity.
2. Preserve command ordering. A body must be acknowledged before commands that refer to it are accepted.
3. Batch commands and snapshots; avoid one message per body or per transform.
4. Include sequence numbers so stale snapshots can be identified.
5. Bound payload sizes and validate shape arrays before passing them to the Jolt bridge.
6. Define behavior for worker crashes, initialization failure, missing browser worker support, and shutdown.
7. Do not silently run both main-thread and worker physics at once.

## Stages

### Stage 1 — architecture and audit (this change)

- Record current physics ownership and the existing Emscripten/Jolt build path.
- Specify worker responsibilities, protocol requirements, fallback behavior, and test gates.
- No runtime behavior changes.

### Stage 2 — worker host and protocol (implemented)

- Added `web/physics-worker/protocol.mjs` with protocol version 1, allow-listed message/command types, envelope validation, request IDs, and stable string entity keys.
- Added `web/physics-worker/host.mjs` with worker startup/readiness timeout, command request correlation and timeout, snapshot sequence filtering, worker error handling, and graceful shutdown.
- Added Node.js mock-worker tests in `web/physics-worker/protocol.test.mjs`.
- Added `web/physics-worker/README.md` documenting the contract and test command.
- Both HTML5 runtime build scripts copy the transport modules into `packages/web/physics-worker/`.
- The runtime now loads the bridge through the shell's early-created dynamic-import promise. The host remains idle in non-worker packages; worker mode starts it from the Web Runtime.

### Stage 3 — worker-owned Jolt WebAssembly (implementation added; verification pending)

- Added `web/build-physics-worker.ps1` and `web/build-physics-worker.sh` to link the existing deterministic `libJolt.a` and `joltc_bridge.cpp` into a separate modularized ES module. The output is configured for a worker environment, without pthreads.
- Added `web/physics-worker/worker.mjs`. It imports the generated module from inside the worker, creates and owns its Jolt world, maps stable entity keys to internal Jolt body IDs, and handles body/character commands, fixed-step simulation, batched transforms, and collision events.
- Geometry arrays are validated and bounded before being copied into WASM memory.
- Generated `jolt-physics-worker.mjs` and `.wasm` files are build artifacts and are not committed.
- `build-runtime.ps1` and `build-runtime.sh` package these files when both `VOODOO_WEB_JOLT=1` and `VOODOO_WEB_PHYSICS_WORKER=1` are set.
- The Chromium smoke page now exercises both the direct host and the runtime command bridge. CI builds the worker module against Jolt and runs this page in headless Chromium. Full scene-level runtime acceptance remains a separate release gate.

### Stage 4 — runtime integration (implemented; browser acceptance pending)

- Added the 'web-physics-worker' Cargo feature. It deliberately does **not** enable 'voodoo-physics/jolt-cpp' in the main-thread WASM module; the worker owns the separately linked Jolt WASM module.
- The Web Runtime collects saved collider descriptors and registers bodies in the worker using stable scene-slot keys. Box, sphere, convex hull, triangle mesh, and plane colliders are mapped to the worker's supported Jolt shapes, with entity/world scale applied before transfer.
- Added an Emscripten-to-JavaScript bridge. The runtime queues setup and frame commands without blocking the render loop; setup commands are batched, kinematic targets and character movement are ordered before each worker step, and frame backpressure is coalesced.
- Worker snapshots apply dynamic transforms to the scene and convert collision pairs back to 'EntityId' values. The existing main and entity-attached Visual Script 'OnCollision' dispatch path receives those events.
- Character create/move, body removal, motion-type changes, kinematic targets, Visual Script impulses, and replicated impulse RPCs are routed to the worker. Collider scale changes rebuild the worker body only when needed and preserve its dynamic linear/angular velocity.
- The existing deterministic 'PhysicsWorld' remains a standby fallback. It is not stepped while the worker is active. Worker startup/runtime failure switches back to the fallback and logs the reason; native builds are unchanged.
- **Run in webworker** is now enabled in the HTML5 package popup only when Web Jolt is selected. The Editor builds the worker module and stages the bridge, worker bootstrap, generated JS module, and WASM alongside the runtime package.
- 'web/build-runtime.ps1' and 'web/build-runtime.sh' support 'VOODOO_WEB_JOLT=1' plus 'VOODOO_WEB_PHYSICS_WORKER=1'. The worker mode uses 'web-runtime,web-physics-worker' for the main WASM runtime; the separately compiled worker module links Jolt.
- CI runs protocol/host tests, compiles the worker-enabled Emscripten runtime, and builds/tests the Jolt worker plus command bridge in headless Chromium. A full packaged scene test still needs to verify VM collision dispatch, character behavior, and Play/Stop/reload on the target browser.

### Stage 5 — optional Jolt internal multithreading

- Evaluate an Emscripten pthread-enabled Jolt build separately.
- Require and document COOP/COEP and cross-origin isolation only for this mode.
- Keep this separate from the dedicated-worker checkbox so users can distinguish the two capabilities.
- Do not enable by default until browser deployment and performance tests pass.

## Test gates

The worker path is not complete until all of the following are tested in a real browser:

- Worker initialization, missing/invalid WASM, worker crash, and clean shutdown (host/bridge and normal Jolt startup/shutdown are covered by the Chromium smoke; deliberate crash/failure injection still needs testing).
- Static ground and triangle-mesh collision.
- Convex hull and box/sphere rigid bodies.
- Dynamic transform synchronization without duplicate or stale updates.
- Collision event delivery to Visual Script.
- Player character create/move/teleport/destroy and grounded state.
- Kinematic targets and impulses.
- Play/Stop, scene reload, and repeated worker startup/shutdown.
- Main-thread rendering and input remain responsive under physics load.
- Non-worker HTML5 mode still works.
- Native Windows Jolt build and its existing non-SIMD/old-hardware settings remain unchanged.

## Non-goals for the first worker milestone

- Moving the Visual Script VM, renderer, or entire runtime into a worker.
- Sharing a live Jolt pointer or Rust `PhysicsWorld` instance across threads.
- Requiring SharedArrayBuffer or cross-origin isolation.
- Enabling Jolt's internal pthread-based multithreading.
- Replacing the existing deterministic fallback backend.

## Acceptance rule

The Editor exposes this as an opt-in experimental package setting, only when Web Jolt is selected. It is not enabled by default. Do not mark the worker path production-ready until the complete scene-level browser gates above pass, including VM collision dispatch, character behavior, Play/Stop, reload, and failure injection. If any worker startup/runtime error occurs, the deterministic fallback must take over and the runtime status must disclose that fallback.
