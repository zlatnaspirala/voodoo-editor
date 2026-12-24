# Web Runtime Networking and Physics Validation

## Browser networking

The standalone Web Runtime uses the shared `voodoo-net` protocol and the Emscripten browser bridge. It does not require Jolt. The Visual Script graph decides when to connect; the runtime does not connect automatically during startup.

### Two-client relay test

1. Start the signaling server on the development machine (default local endpoint: `ws://127.0.0.1:9090/ws`).
2. Serve the same exported Web Runtime package from a local HTTP server.
3. Open the runtime in two separate browser tabs/windows.
4. In the project Visual Script, trigger a **Net Connect** node from an explicit event such as `OnStart`, using the same signaling URL and room in both clients. For a manual test, a UI/button event can trigger Connect instead.
5. Enable Network Sync for a pre-existing scene entity in the saved project. Start with Position + Rotation + Scale at 20 Hz.
6. Confirm both tabs report `[RuntimeNet] Connected`, and that the peer count changes when the second tab joins.
7. Move the synchronized entity on the client that receives ownership. Confirm the other tab receives its transform updates and reports non-zero `received_packets`.
8. Disconnect the client that owns the synchronized entity. Confirm the other tab receives `[RuntimeNet] Ownership released`, claims the now-unowned slot, and resumes simulation; then confirm its peer count returns to zero after the final client disconnects.

The test deliberately uses an entity already present in both copies of the scene. Transform replication addresses scene slots, so both clients must load the same entity ordering. Runtime prefab instantiation and network-ID-based dynamic spawn/despawn are not implemented yet; a received spawn/despawn event is diagnosed rather than silently treated as a spawned scene object.

### Expected browser diagnostics

- `[RuntimeNet] Connect requested`
- `[RuntimeNet] Signaling WebSocket opened`
- `[RuntimeNet] Connected and joined room`
- `[RuntimeNet] Status: connected=true, peers=...`
- `[RuntimeNet] Ownership assigned`
- `[RuntimeNet] Replication: received_packets=...`

For remote deployments, use `wss://`. Browsers block insecure WebSocket connections from secure HTTPS pages.

## Web physics backend

The browser build must link a Jolt library compiled for WebAssembly; a native Windows `Jolt.lib` cannot be linked into an Emscripten build. The existing `voodoo-physics` C++ bridge and `PhysicsWorld` API are shared by native and Web builds.

### Build Jolt for WebAssembly

Use the same JoltPhysics checkout referenced by `JOLT_PHYSICS_DIR`. Activate
the Emscripten SDK in the terminal, then run the repository helper from the
Voodoo Rust root:

```powershell
$env:JOLT_PHYSICS_DIR = "F:\path\to\JoltPhysics"
web/build-jolt-wasm.ps1
$env:VOODOO_WEB_JOLT = "1"
web/build-runtime.ps1
```

The helper builds Jolt's static `libJolt.a` in
`Build/WASM_Distribution` with cross-platform determinism enabled, the custom
allocator disabled, and WASM SIMD/threads disabled for the initial baseline.
The physics build script searches the standard `Build/WASM_Distribution`,
`Build/WASM_Release`, and `Build/WASM_Debug` output folders for that archive.
If the library is stored elsewhere, set `JOLT_WASM_LIBRARY_DIR` to the folder
containing it.

The Windows runtime continues to link the Windows Jolt library using the same
feature. Web builds without `VOODOO_WEB_JOLT=1` intentionally keep the
deterministic fallback.
### Fallback capability limits

The deterministic fallback remains intentionally limited:
- Dynamic bodies integrate gravity and resolve their vertical support against sampled static terrain triangles/planes.
- It is not a general rigid-body solver.
- It does not resolve dynamic-vs-dynamic or general body-pair contacts.
- It does not generate collision events.
- It does not provide general convex-hull or triangle-mesh rigid-body collision.
- XPBD soft bodies are a separate supported subsystem.

The capability flags printed by `[RuntimePhysics]` are authoritative. Do not interpret body registration as proof that full collision simulation is active. Jolt builds report rigid-body dynamics, collision events, static triangle meshes, and convex hulls; fallback builds must continue reporting those capabilities as unavailable.

### Validation before enabling it by default

- Build native Windows with `jolt-cpp` and run the existing collider regression scene.
- Build Emscripten with the matching Jolt WebAssembly archive and verify the runtime reports `Jolt Physics WebAssembly` and all four supported capability flags.
- Test box/sphere dynamic contacts, static triangle-mesh ground, convex-hull contacts, restitution, kinematic pushing, and collision event delivery.
- Run the same scene in two browser clients. Only the owner simulates and emits authoritative transforms; non-owners apply replicated state and must not run a second competing simulation.
- Verify ownership transfer changes the simulation authority cleanly and that remote transforms do not get overwritten by local physics.

Do not advertise browser/native parity until these tests pass on the actual WebAssembly package.
