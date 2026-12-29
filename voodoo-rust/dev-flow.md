
Important implementation order:

I would not start by building the whole bridge immediately.
1. Finish browser rendering and input interaction.
2. Establish a clean browser editor build independent of the HTML5 game package.
3. Implement a small local service with health check and authenticated WebSocket connection.
4. Connect project open/save and directory listing.
5. Add asynchronous import/build jobs with progress events.
6. Integrate the launcher and dedicated Package menu target.
7. Test that normal HTML5 game packages contain no editor GUI or local service dependencies.

One important architectural choice: project variables will live in the main VM instance, not in entity sub-script VMs. That keeps their values shared across the main graph’s events and ticks, while leaving sub-script scopes independent.

## Force fields, cloth, and soft bodies

### Architecture rule: one force-field source of truth

All field types must be evaluated by one shared implementation in `voodoo-physics`.
Do not add separate wind, radial, vortex, drag, or falloff formulas to the Jolt
bridge, the cloth solver, editor code, or individual VM nodes.

The shared evaluator receives a field definition and a world-space sample
(position, velocity, and mass where relevant), then returns a world-space force.
The rigid-body adapter and XPBD particle adapter only translate that result into
their respective solver APIs. This keeps the math, falloff, filtering, and ignore
rules identical across rigid and soft bodies.

### Planned field model

- **Field kinds:** Directional, Wind, Radial Attract, Radial Repel, Vortex, and Drag.
- **Influence shapes:** Infinite, Sphere, Box, and Capsule.
- **Common settings:** enabled, strength, direction, range, falloff, and optional
  turbulence parameters. Clamp and validate non-finite values at the boundary.
- **Filtering:** affect all eligible physics objects by default; support layer/tag
  filtering when those systems are available.
- **Ignore list:** explicit entity exclusions, with an option to ignore rigid
  bodies, soft bodies, or both. Removing an entity must also remove or safely
  invalidate its resolved runtime reference.

### Persistence and entity references

Force-field settings are project data and must round-trip through the shared
project file format. Never serialize transient ECS `EntityId` values: their
slots/generations are runtime implementation details and are not stable after
reload. Add a stable project-local entity identifier to saved entities, persist
ignore-list references using that identifier, then resolve them when a scene is
loaded. Missing references must be ignored safely; they must never accidentally
bind to a different entity that reused an ECS slot.

### Simulation order and performance

1. Resolve field transforms and build/reuse the active-field list when scene
   components change, not by rebuilding it for every particle/body.
2. Advance physics on the existing fixed-step clock.
3. Evaluate the shared field contribution for each eligible dynamic rigid body
   and soft-body particle at each fixed substep.
4. Apply forces through the backend adapter before that substep is simulated.
5. Keep field evaluation allocation-free in the hot path. Reuse scratch buffers,
   precompute invariant shape data, and avoid per-frame entity scans where
   cached registration can be maintained safely.

Jolt must receive continuous forces (not an impulse once per rendered frame) for
continuous fields. The XPBD solver must consume the same force result as an
external acceleration/force term. Do not replace or destabilize the existing Jolt
body lifecycle while adding this path.

### Editor entry points

- Add a **Force Fields** entry under the main **Add > Physics** menu. It creates
  a scene entity with a force-field component and selects it in the hierarchy.
- Keep the selected field's settings in the normal inspector workflow.
- Provide a small Force Fields manager/list entry point from the Physics menu
  when useful for finding fields and editing their enabled state.
- Visualize finite influence shapes and direction in the scene view; gizmos are
  editor-only and must not leak into runtime packages.
- The current disabled `Force Field Area · not yet wired to Jolt` menu placeholder
  is not a working feature. Replace it only after the shared evaluator and at
  least one rigid-body integration path are functional.

### Visual scripting nodes

Add nodes to the existing physics category and route all commands through the
runtime host into the shared field registry. Initial node set:

- **Set Force Field Enabled** — stable field reference + enabled boolean.
- **Set Force Field Strength** — stable field reference + scalar strength.
- **Set Force Field Direction** — stable field reference + world/local direction.
- **Get Force Field Enabled** — stable field reference + boolean result.

Nodes must not contain force equations or apply a second force calculation.
They only mutate/query field settings. Validate stale field references and make
missing fields a safe no-op (with a useful diagnostic where possible).

### Cloth and soft-body integration

Keep the XPBD implementation separate from Jolt's rigid-body API, but feed it
the same shared force samples. Cloth/soft-body settings remain serializable
project components. Simulated vertex positions should update existing dynamic
GPU geometry buffers through partial writes; do not rebuild geometry or GPU
resources every frame. Native and Web runtime behavior must use the same saved
settings and force evaluation rules.

### Implementation checklist

- [ ] Add stable project-local entity IDs and safe ignore-list persistence.
- [ ] Add serializable force-field component/settings and migration defaults.
- [ ] Implement shared field math, shape tests, falloff, filters, and ignore rules.
- [ ] Add continuous-force support to Jolt and the deterministic fallback.
- [ ] Feed shared forces into XPBD cloth/soft-body particles.
- [ ] Register/unregister fields with scene lifecycle changes without hot-loop scans.
- [ ] Add editor creation, inspector controls, manager entry, and scene gizmos.
- [ ] Add the four VM nodes and runtime host/bytecode support.
- [ ] Add save/load, field-math, ignore-list, solver-integration, and native/Web tests.
- [ ] Remove the disabled placeholder only when the feature is genuinely wired.


LAST:

1. First fix: in crates/voodoo-runtime/src/networking.rs, inspect apply_replication_packets(). Before physics.teleport_body(...), check whether this client owns the entity. If it does, don't apply incoming transforms to its Dynamic body.
2. Then add remote interpolation: remote-owned Dynamic bodies should follow their owner's snapshots smoothly, not compete with local simulation.
3. Kinematic bodies: accept updates from their authority.
4. Static bodies: replicate only when their transform actually changes.
5. Test two clients: push a cube on Client A; Client B should see it move smoothly. Client B must not overwrite Client A's simulation.

## Destructible mesh foundation

The next planned feature is documented in [destructible-mesh.md](destructible-mesh.md).
Build it in small vertical slices: inspect current mesh/Jolt APIs, implement deterministic cube plane slicing, render two fragments, add cheap AABB debris motion through `KinematicCustomSystem`, then add optional Jolt convex-body simulation. Explosion fragmentation, arbitrary mesh robustness, editor/VM integration, persistence, and networking come later.

Architectural constraints:
- Keep fracture geometry independent of editor UI and physics backends.
- Keep `KinematicCustomSystem` a cheap AABB kinematic solver; do not turn it into a rigid-body engine.
- Use Jolt convex shapes for natural rotation and rigid chunk collisions on supported native targets; do not make Jolt mandatory for Web.
- Keep source mesh assets immutable and generated geometry out of project JSON; use normal/internal assets for large payloads.
- Start the next session with Stage 0 inspection and Stage 1 cube plane-slice tests only.
