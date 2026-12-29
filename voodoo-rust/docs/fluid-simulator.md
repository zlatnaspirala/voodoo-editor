# GPU Fluid Simulator

Status: GPU SPH solver, depth-aware particle renderer, saved Fluid Simulation entity, component inspector, fixed-step runtime integration and VM control nodes are implemented on `dev`. Cross-platform CI and live native GPU stability validation are pending.

## Technology decision

Implement a dedicated GPU Smoothed Particle Hydrodynamics (SPH) solver. Jolt remains the rigid-body/collider backend; it is not the fluid solver. Fluid-to-rigid interaction will be a narrow, batched coupling layer using stable entity IDs and impulses. The fluid crate must not depend on Jolt.

The RHI exposes compute pipelines, storage buffers, dispatch, storage-buffer binding limits and explicit destruction for shaders, bind-group layouts, bind groups and pipelines. WGPU and Emdawn report the actual device limits through `DeviceCaps`; the solver separately applies a configurable memory budget.

## Runtime isolation

- voodoo-fluid contains component settings and simulation primitives only; no editor, windowing or renderer-backend dependencies.
- `voodoo-runtime/fluid-simulation` gates the system and pulls in `voodoo-fluid`; native-runtime and web-runtime currently enable it.
- The Editor enables it for authoring/Play preview.
- Devices without compute/storage support report fluid as unsupported. Never silently run an expensive O(N²) CPU fallback.
- A later packaging optimization can omit the feature for projects with no fluid entities.

## Authored settings

The first settings model includes enable state, solver/backend policy, quality preset, live particle count, maximum capacity, smoothing and particle radii, rest density, pressure stiffness, viscosity, particle mass, gravity, fixed timestep, bounded substeps, simulation bounds, adaptive quality and a simulation-time target.

Only these small settings belong in project JSON. Particle arrays, spatial grids, neighbor lists, GPU buffers, density caches and render surfaces are transient allocations and must never be serialized.

All values are validated before resource allocation. Initial capacity is capped at 262,144 particles, then limited further by actual device storage-buffer limits and a configurable memory budget.

## GPU simulation design

Avoid all-pairs particle interaction. Use a uniform spatial grid / hashed cell structure:

1. Clear cell heads.
2. Insert particle indices into cell lists using atomics.
3. Compute density and pressure from neighboring cells.
4. Compute pressure and viscosity forces.
5. Integrate velocity and position using a fixed timestep.
6. Resolve simulation bounds and optional collider interaction.
7. Render from persistent GPU particle buffers.

Use a cell size at least the SPH smoothing radius and search the 27 adjacent cells. Every dispatch bounds-checks against live particle count. Use ping-pong buffers where read/write aliasing would create hazards. Allocate pipelines and buffers on component creation or capacity changes, never per frame.

## Falling particle block smoke scene

The first smoke scene uses `FluidParticleBlock::falling_block(&FluidSettings::default(), [8, 8, 8], 0.14, [0.0, 2.0, 0.0])`. It produces 512 particles arranged as a centered lattice block, initially at rest and above the center of the bounded simulation domain. The helper estimates the equilibrium rest density for that lattice so the block is not initialized with an arbitrary 1,000-unit pressure target.

The deterministic compute/render smoke example is `cargo run -p voodoo-editor --example 11_gpu_fluid_falling_block`. It creates the block, constructs the GPU solver and records fixed substeps into the frame's existing command encoder. Naga validation tests cover every compute entry point and both particle-render stages. The native smoke example creates the real WGPU compute and particle-render pipelines against the active adapter; run it on a Windows GPU with the command above to verify pipeline creation and live motion. Cross-platform CI compilation does not replace this hardware smoke test. The simulation domain currently supplies six boundary planes; a separate floor mesh/render pass is not part of this smoke test. The CPU helper only creates initial data; it does not simulate particles. The example renders the live positions as depth-correct sphere impostors directly from the solver's ping-pong storage buffers. The renderer creates the two bind groups once, switches the active state without rebuilding resources, and draws into the scene HDR/depth targets before post-processing. There is no CPU readback or per-frame GPU resource creation.

## Adaptive performance

Quality presets are starting points, not locks: Low 2,048; Medium 8,192; High 32,768; Ultra 65,536. The generic `FluidSettings` default is 4,096 particles with 8,192 capacity. The Stage 1 falling-block entity deliberately starts with 512 particles and 2,048 capacity for predictable first-run testing.

Keep allocation capacity stable and adapt the active particle count using smoothed simulation timing. Reduce active count/substeps when over budget and restore gradually after sustained headroom. Track simulation cost separately from particle rendering cost. Expose active count, capacity, simulation milliseconds, capped steps and selected backend as diagnostics.

## Editor and VM contract

`Add -> Fluid simulation` creates a dedicated `FluidSimulation` scene entity. Its small `FluidSettings` component is serialized on the entity; particles and GPU allocations are recreated at runtime. The Inspector currently exposes enable, pressure stiffness, viscosity, smoothing radius, particle radius, gravity and fixed-step controls. Editing these settings recreates the transient solver. Editor simulation advances only while VM Play is active; Stop releases the transient solver resources. Visual Scripts expose typed Float and Vec3 property Get/Set nodes, Set Enabled and Reset Simulation. Each node targets a scene transform slot (normally supplied by Get Scene Object), not a persistent entity ID. Writable live properties are `pressure_stiffness`, `viscosity`, `particle_radius`, `rest_density`, `particle_mass`, `fixed_time_step`, `max_substeps` and `gravity`. Float getters also expose `particle_count`, `max_particles` and `smoothing_radius` as read-only values. VM overrides live in `FluidRuntimeSystem` and do not mutate the authored project settings; Reset re-seeds the deterministic block while preserving live overrides.

## Stages

### Milestone 0 — this commit
- Add isolated voodoo-fluid settings crate.
- Add bounded defaults, validation and adaptive particle-budget helper.
- Add opt-in runtime Cargo feature.
- Keep default game runtime free of the fluid crate.

### Milestone 1 — GPU SPH core
- Persistent RHI particle/state buffers and ping-pong integration.
- Spatial-grid cell lists, density/pressure, pressure/viscosity acceleration and fixed-step integration compute passes.
- Added `FluidParticleBlock::falling_block`: deterministic 8×8×8 seed (512 particles), zero initial velocity, lattice-derived rest density and bounds validation.
- The demo seed is generated on the CPU once; all per-step neighbor search and simulation work remains on the GPU.
- Actual `DeviceCaps` storage-binding size/count and total-memory budget are checked before allocations.
- Added explicit RHI destruction for solver buffers, bind groups, bind-group layouts, shaders and compute pipelines.
- Added Naga WGSL validation tests for all five compute entry points.
- Added an Editor frame-encoder compute hook and a fixed-step smoke example so SPH dispatches run in the same command buffer as the frame.
- Added a GPU-driven particle render pass with depth-correct sphere impostors, persistent bind groups for both ping-pong states, and direct reads from solver storage buffers.
- Pending: CI execution of the native WGPU pipeline test and live GPU density/pressure/stability inspection; soft intersections and higher-quality surface reconstruction. 


### Milestone 2 — particle rendering
- [x] Render from GPU-resident particle data without readback.
- [x] Depth-aware sphere impostors integrated before scene post-processing.
- [ ] Soft intersections and optional surface reconstruction at higher quality; particles remain the fallback.

### Milestone 3 — scene/editor integration
- [x] Backwards-compatible optional fluid component on saved entities.
- [x] `Add -> Fluid simulation` scene entity and contextual SPH inspector.
- [x] Persist only settings; all simulation allocations remain transient.
- [x] Shared `FluidRuntimeSystem` integrated into Editor Play, native runtime and WebGPU runtime fixed-step frame loops.

### Milestone 4 — VM integration
- [x] Typed Float and Vec3 property Get/Set nodes.
- [x] Set Enabled and Reset Simulation nodes.
- [x] Keep VM runtime overrides separate from authored project settings.
- [x] Wire the same controls through Editor, native runtime and Web runtime script hosts.
- [ ] Verify Play/Stop, reload and destruction in a live Windows Editor session.

### Milestone 5 — physics coupling and profiling
- Batched fluid-to-rigid impulses and collision filtering.
- Profile Windows, WebGPU, Android and low-end integrated GPUs.
- Set production presets from measured results.

## Acceptance gates

- Runtime targets can omit `fluid-simulation` when building with `--no-default-features` and without the native/web runtime feature.
- Editor can construct and serialize settings.
- Invalid settings fail before GPU allocation.
- GPU neighbor search is spatial, not all-pairs.
- No per-frame GPU resource allocation.
- Capacity is bounded by settings, actual RHI device storage limits and memory budget.
- Unsupported hardware reports a clear status.
- Entity removal releases resources and VM references.
