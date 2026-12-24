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
8. Trigger **Net Disconnect** and confirm the signaling socket closes and peer count returns to zero.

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

The browser build cannot load the native Jolt C++ library or a Windows `Jolt.lib`. Setting `JOLT_PHYSICS_DIR` on a native build does not change the Emscripten backend.

The current deterministic fallback is intentionally limited:
- Dynamic bodies integrate gravity and resolve their vertical support against sampled static terrain triangles/planes.
- It is not a general rigid-body solver.
- It does not resolve dynamic-vs-dynamic or general body-pair contacts.
- It does not generate collision events.
- It does not provide general convex-hull or triangle-mesh rigid-body collision.
- XPBD soft bodies are a separate supported subsystem.

The capability flags printed by `[RuntimePhysics]` are authoritative. Do not interpret body registration as proof that full collision simulation is active.

A browser-capable rigid-body backend should be evaluated as a separate architecture change (for example, a Rust/WASM physics implementation behind the existing `PhysicsWorld` API), while native builds retain Jolt. Do not advertise fallback parity with Jolt until the backend passes the same collider, contact, ownership, and replication tests.
