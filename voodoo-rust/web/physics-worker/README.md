# Physics worker transport (Stage 2)

This directory contains the versioned browser message contract and the main-thread worker host. It is deliberately transport-only: **there is no Jolt WASM module or physics simulation in this stage**.

## Files

- `protocol.mjs`: protocol version, message/command names, envelope creation, and validation.
- `host.mjs`: worker lifecycle, readiness timeout, request correlation/timeouts, snapshot sequencing, error handling, and shutdown.
- `protocol.test.mjs`: Node.js tests using a mock Worker implementation.

## Contract

Every message carries `protocolVersion`, `type`, a monotonically increasing `sequence`, and an object `payload`. Request/response messages also carry a bounded string `requestId`. Cross-thread entity identity is a stable string key, never a Rust pointer, ECS address, or Jolt body ID.

Commands are allow-listed in `PhysicsWorkerCommand`. The protocol includes body lifecycle, kinematic targets, impulses, character-controller lifecycle/movement, and fixed-step requests. The host rejects commands before readiness and fails pending requests on worker errors.

## Tests

From the repository root:

```sh
node --test web/physics-worker/protocol.test.mjs
```

## Stage boundary

No runtime code instantiates this host yet. No worker checkbox is exposed. The runtime continues using its current main-thread physics backend. Stage 3 will add the worker-side Jolt module and implementation; runtime integration is Stage 4.
