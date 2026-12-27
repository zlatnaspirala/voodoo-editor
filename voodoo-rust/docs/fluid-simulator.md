# GPU Fluid Simulator

Status: GPU SPH solver and first depth-aware GPU particle renderer are implemented on `dev`; native Windows validation is pending.

## Technology decision

Implement a dedicated GPU Smoothed Particle Hydrodynamics (SPH) solver. Jolt remains the rigid-body/collider backend; it is not the fluid solver. Fluid-to-rigid interaction will be a narrow, batched coupling layer using stable entity IDs and impulses. The fluid crate must not depend on Jolt.

The existing RHI exposes compute pipelines, storage buffers, dispatch and device compute capability. The fluid solver should use these abstractions instead of depending directly on wgpu, allowing native and supported WebGPU backends to share the implementation.

## Runtime isolation

- voodoo-fluid contains component settings and simulation primitives only; no editor, windowing or renderer-backend dependencies.
- voodoo-runtime/fluid-simulation is opt-in and pulls in voodoo-fluid.
- Ordinary game runtime builds do not enable this feature.
- The Editor enables it for authoring/preview.
- Devices without compute/storage support report fluid as unsupported. Never silently run an expensive O(N²) CPU fallback.
- Package tooling must eventually enable the feature only when the project contains a fluid component or explicitly requests it. Editor activation is temporary until per-project package feature selection exists.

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

The native compute smoke example is `cargo run -p voodoo-editor --example 11_gpu_fluid_falling_block`. It creates the block, constructs the GPU solver and records fixed substeps into the frame's existing command encoder. The simulation domain currently supplies six boundary planes; a separate floor mesh/render pass is not part of this smoke test. The CPU helper only creates initial data; it does not simulate particles. The example renders the live positions as depth-correct sphere impostors directly from the solver's ping-pong storage buffers. The renderer creates the two bind groups once, switches the active state without rebuilding resources, and draws into the scene HDR/depth targets before post-processing. There is no CPU readback or per-frame GPU resource creation.

## Adaptive performance

Quality presets are starting points, not locks: Low 2,048; Medium 8,192; High 32,768; Ultra 65,536. The component starts at 4,096 particles with 8,192 capacity.

Keep allocation capacity stable and adapt the active particle count using smoothed simulation timing. Reduce active count/substeps when over budget and restore gradually after sustained headroom. Track simulation cost separately from particle rendering cost. Expose active count, capacity, simulation milliseconds, capped steps and selected backend as diagnostics.

## Editor and VM contract

The selected Fluid Simulator entity will expose General, Particles, Fluid, Simulation and Performance sections. Every editable setting must have a typed VM Get/Set operation. Inspector edits update authored defaults; VM writes update live runtime values. Capacity changes may recreate buffers; scalar changes should update a small config buffer. Runtime overrides must not mutate saved defaults. Play starts from authored defaults; Stop destroys transient state.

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
- Device storage-binding limits and total-memory budget are checked before allocations.
- Added an Editor frame-encoder compute hook and a fixed-step smoke example so SPH dispatches run in the same command buffer as the frame.
- Added a GPU-driven particle render pass with depth-correct sphere impostors, persistent bind groups for both ping-pong states, and direct reads from solver storage buffers.
- Pending: native Windows shader/build validation, soft particle intersections and higher-quality surface reconstruction. 


### Milestone 2 — particle rendering
- [x] Render from GPU-resident particle data without readback.
- [x] Depth-aware sphere impostors integrated before scene post-processing.
- [ ] Soft intersections and optional surface reconstruction at higher quality; particles remain the fallback.

### Milestone 3 — scene/editor integration
- Backwards-compatible optional fluid component on saved entities.
- Fluid Simulator creation and contextual inspector.
- Persist only settings; all simulation allocations remain transient.

### Milestone 4 — VM integration
- Typed property Get/Set nodes plus enable/reset.
- Separate authored defaults from runtime overrides.
- Verify Play/Stop, reload and destruction.

### Milestone 5 — physics coupling and profiling
- Batched fluid-to-rigid impulses and collision filtering.
- Profile Windows, WebGPU, Android and low-end integrated GPUs.
- Set production presets from measured results.

## Acceptance gates

- Default runtime does not compile/link voodoo-fluid.
- Editor can construct and serialize settings.
- Invalid settings fail before GPU allocation.
- GPU neighbor search is spatial, not all-pairs.
- No per-frame GPU resource allocation.
- Capacity is bounded by settings, caller-supplied device storage limits and memory budget.
- Unsupported hardware reports a clear status.
- Entity removal releases resources and VM references.
