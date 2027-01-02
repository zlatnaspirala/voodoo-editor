# Destructible Mesh — Development Plan

Status: **Stage 3 implementation authored — runtime integration and Cargo verification pending**  
Working branch: `dev`  
Scope: runtime mesh fragmentation, slice/explosion events, and optional physical simulation of resulting chunks.

## 1.0.0 release gate — no deferred stages

**1.0.0 is the final release target for this feature, not an early prototype milestone.**
Every stage below is required before the feature can be called complete. Do not move
Jolt support, explosion fragmentation, supported arbitrary-mesh topology, VM/runtime
integration, persistence, or lifecycle cleanup into a post-1.0 follow-up.

The release must provide:

- An editor-owned acceptance scene and visual-script graph that exercise the production
  fracture VM nodes through the normal editor Play lifecycle.
- A production VM fracture operation that invokes the same runtime fracture services
  used by native and Web runtime hosts and editor Play mode.
- Fixed-step debris integration, safe Play/Stop and scene teardown, and resource cleanup.
- Deterministic slicing for supported closed manifold meshes, with explicit safe
  rejection of unsupported/open/non-manifold inputs.
- Multi-fragment explosion support with deterministic budgets and safety limits.
- KinematicCustom fallback on every supported runtime target and Jolt convex-body
  simulation on supported native targets.
- Tests plus a visual runtime acceptance demo covering rendering, collision, reset,
  cleanup, and platform behavior.

A stage is complete only when its implementation, tests, and relevant runtime acceptance
checks pass. Authored code or a successful compile alone is not sufficient.

## Goal

Allow an arbitrary renderable mesh to be fractured into smaller mesh fragments at runtime. A slice or explosion produces independent chunk instances. Each chunk can then be animated cheaply by the non-physics kinematic system or promoted to a real rigid body through `voodoo-physics` / Jolt when natural collisions and rotation are required.

The first milestone is deliberately small: prove the complete pipeline in the editor with a cube, one plane cut, two renderable pieces, and a reliable fallback movement mode. Do not attempt arbitrary production meshes or complex fracture patterns in the first implementation.

## Explosion authoring and execution contract

Explosion creation and execution are owned by the visual-script VM.

- **Volumetric Explosion** remains a force-field action. Its Manual inputs are Origin,
  Radius, Strength, and Upward Bias; it pushes eligible fragments that already exist.
- **Explode Mesh** is a separate fracture action. It targets a mesh entity, generates
  multiple segments, converts them to the selected simulation mode, and applies radial
  launch impulses to the new pieces.

Do not merge these two meanings: one pushes existing debris; the other creates debris
by fracturing the target object. Both actions are triggered by VM execution.

Any scene-hierarchy entry, volume outline, or gizmo added to help authors position and
size an explosion is editor-side visualization/configuration only. It must not create
an independently executing gameplay object, apply forces, or trigger an explosion when
selected, moved, resized, or loaded. The visualization supplies or previews parameters
for the VM node; the VM node remains responsible for triggering the action.

Do not add a second scene-triggered explosion node or an automatic scene explosion
component. Preserve the principle: **explosions are created and triggered from VM**.

## Existing foundation discovered

- `voodoo-core::KinematicCustomSystem` already provides zero-physics AABB colliders, static blockers, movers, triggers, wall sliding, step-up, overlap queries, raycasts, and transform synchronization.
- `KinematicCustomSystem::set_center` can reposition a registered collider. `sync_to_transforms` writes mover positions back to the transform pool.
- The current custom solver is intentionally **not** a rigid-body solver: it has no mass/inertia, angular dynamics, impulses, resting stacks, or natural rigid-body contact response. Preserve that distinction.
- `voodoo-physics` already contains the Jolt bridge / `PhysicsWorld` and convex shape support should be inspected and reused rather than introducing a second rigid-body backend.
- `voodoo-physics` also contains soft-body mesh code, but soft-body deformation is not a substitute for rigid fracture chunks.
- Workspace already has a dedicated `voodoo-physics` crate; geometry/fracture algorithms should remain independent of editor UI and optional physics backend dependencies.

## Architectural direction

### Separate geometry fracture from chunk simulation

Use three layers with clear ownership:

1. **Fracture geometry layer** — takes source mesh geometry and a deterministic fracture request; returns fragment mesh data plus metadata (centroid, bounds, volume estimate, cut surfaces). It must not depend on Jolt, editor UI, or runtime entity IDs.
2. **Fragment runtime layer** — creates chunk entities/render instances, tracks their source asset and fracture event, and selects a simulation mode.
3. **Simulation adapters** — custom AABB kinematic movement for cheap/simple debris, or Jolt convex rigid bodies for physically convincing chunks.

This allows the same fractured geometry to be rendered on Web and native targets even where the C++ Jolt backend is unavailable.

### KinematicCustomSystem: extend carefully

Keep `KinematicCustomSystem` as a cheap non-physics system. Add only the capabilities needed for chunk movement:

- A clear API to set/teleport a collider center and synchronize its owning transform.
- A way to update collider extents when a chunk's bounds change.
- A velocity/gravity integration helper only if it fits the current fixed-step ownership; otherwise keep velocity in a separate debris-motion component/system.
- AABB-vs-AABB collision and slide/stop response, with reusable scratch storage and no per-fragment hot-loop allocations.
- Optional broadphase acceleration (uniform grid / spatial hash first, BVH if profiling justifies it) so debris does not require checking every chunk against every blocker.
- Collision layers/masks and deterministic filtering.

Do **not** silently turn this system into a rigid-body engine. Its cheap mode may approximate rotation visually or keep chunks axis-aligned; it must not claim natural angular collision response or stable physical stacking.

### Jolt path

For selected chunks, build a convex collision shape from the generated fragment vertices and create a dynamic body with mass, friction, restitution, linear velocity, and angular velocity. Reuse existing `voodoo-physics` shape/body lifecycle APIs. Do not add Jolt types to `voodoo-core` or make Jolt mandatory for Web builds.

A cube sliced into two convex pieces is the first Jolt acceptance test. Each piece should fall, rotate, collide with the ground and each other, and settle without tunneling or leaking bodies. The custom AABB path remains available when Jolt is disabled or unavailable.

### Mesh and asset ownership

- Source mesh assets remain immutable. Fracture creates new runtime fragment geometry; it must not destructively rewrite the imported source asset.
- Do not store generated vertex/index payloads in project JSON. Keep large geometry in normal assets or internal cached assets.
- Project JSON may store small fracture settings, stable source references, and optional deterministic fracture seeds/pattern references.
- Runtime fragments should be cleaned up as one fracture group when their lifetime ends or the source scene is unloaded.
- Use existing mesh upload/update paths and avoid recreating GPU resources every frame. Geometry is uploaded when a fragment is created; transforms update thereafter.
- A deterministic seed should make repeated fracture generation reproducible where the input geometry and algorithm version are unchanged.

## Development stages

### Stage 0 — Inspect and lock down existing APIs

- [ ] Read the complete `KinematicCustomSystem` API and its current tests.
- [ ] Inspect `PhysicsWorld`, FFI/Jolt shape creation, convex hull construction, body creation/removal, and transform synchronization.
- [ ] Inspect mesh vertex/index formats, CPU-side mesh availability, asset ownership, and render upload paths.
- [ ] Identify a backend-neutral location for fracture geometry code. Prefer a focused module or crate; do not put geometry algorithms in editor UI.
- [ ] Write down coordinate-space, winding, normal, and transform conventions before cutting meshes.

**Exit:** a short API map identifies exact reusable functions and the smallest missing extension points. No behavior changes yet.

### Stage 0 inspection notes (dev)

- `PackedVertex` contains position, normal, tangent, and UV; `GeometryBucket` owns CPU vertices plus four LOD index buffers and meshlet data.
- `voodoo-gltf` is a suitable backend-neutral home for the first fracture geometry module: it already owns imported/procedural mesh formats and has no Jolt dependency.
- `KinematicCustomSystem` exposes `register`, `set_center`, `move_and_slide_fast`, and `sync_to_transforms`; its existing `Mover` role is the cheap AABB movement path, not a rigid-body solver.
- `PhysicsWorld` already supports `BodyShape::ConvexHull` and `add_body`; its entity lifecycle includes `remove_entity`. The Jolt FFI already has convex-hull creation, so no new physics backend is needed.
- The soft-body runtime demonstrates the existing render pattern for private fragment meshes: upload geometry once through `renderer.geometry.push_geometry` and then update transforms independently.

### Stage 1 — Deterministic plane slicing of a cube (first implementation)

- [x] Add a pure geometry operation that clips triangles against a plane into positive and negative sides.
- [x] Interpolate position and supported vertex attributes at edge intersections (at minimum normals/UVs when present).
- [x] Collect cut-boundary points, build a closed cap polygon, triangulate it, and assign consistent winding/normals.
- [x] Return two independent mesh buffers and metadata (local centroid, AABB, approximate volume).
- [x] Validate the input: reject or report degenerate planes, empty sides, open/non-manifold boundaries, and unsupported topology instead of emitting corrupt geometry.
- [x] Add unit tests for axis-aligned and oblique cuts, watertight caps, winding, bounds, and deterministic output.

**Exit:** geometry implementation and cube/oblique/watertight tests are authored. Test execution is still pending CI/local Cargo verification; do not treat the exit as verified until the tests pass.

### Stage 2 — Runtime fragment creation and rendering

- [x] Create two runtime fragment scene instances from Stage 1 output.
- [x] Preserve the source object's local/world placement, including nested parents, by composing the centroid offset with its local transform.
- [x] Recenter each fragment's local vertices around its volume centroid and compensate its entity transform.
- [x] Upload each fragment geometry once through the existing MegaGeometryPool path; transforms remain normal scene transforms.
- [x] Keep the source object intact until both fragment geometries have been generated and uploaded, then hide the source instance.
- [ ] Add full cleanup for fragment mesh allocations, render instances, and fracture groups. MegaGeometryPool currently has no mesh free-list API; restore_source currently hides the fragments and restores source visibility without reclaiming GPU mesh allocations.
- [x] Add a nested-parent transform regression test that compares multiple points on the recentered fragment against the original source-local geometry transformed through the parent hierarchy.

**Stage 2 implementation notes (dev)**

- Added `voodoo-runtime::FractureRuntimeSystem::split_entity_by_plane` and exported its public result/error types.
- The API validates source entity, render instance, and MeshId before slicing; failed slice requests leave the scene unchanged.
- Positive and negative fragments receive private MeshIds, sibling entities under the same parent, the source material and shadow flag, and centroid-compensated transforms.
- The original source mesh/asset is not modified or despawned. It is hidden only after both fragment entities are attached.
- `restore_source` restores source visibility and hides the generated fragment instances. GPU mesh reclamation is deferred because the current renderer pool is append-only.
- Added transform unit tests covering rotated, non-uniformly scaled source transforms and point preservation under a nested parent transform. The user has confirmed the existing Stage 1/2 test suite passes; the newly added nested-parent regression test still needs to be run. Runtime render verification remains pending.

**Exit:** pending runtime smoke test: slicing a cube must visibly replace it with two independently transformable chunks without a one-frame gap or visual pop.

### Stage 3 — Cheap custom debris motion (no Jolt)

- [x] Add a small debris-motion state: linear velocity, gravity scale, lifetime/sleep threshold, and optional visual angular motion.
- [x] Derive a conservative world AABB from each fragment's render bounds and register a kinematic mover collider.
- [x] Keep debris in a separate runtime collection without changing Mover/StaticBlocker/TriggerZone semantics.
- [x] Resolve movement against static AABB blockers through the existing `move_and_slide_fast` solver; the caller supplies the fixed-step delta.
- [x] Convert resolved world displacement through the parent world matrix before updating the fragment's local transform.
- [x] Remove expired fragment colliders and despawn their scene entities; remove colliders when debris is detached.
- [x] Reuse the entity-key scratch buffer so the steady-state tick does not allocate while enumerating debris.
- [x] Document limitations: no true angular inertia, no realistic chunk-to-chunk rigid-body response, and conservative sphere-derived AABB collision for non-box geometry.

**Stage 3 implementation notes (dev)**

- Added `FractureDebrisSystem` and `FractureDebrisSettings` in `voodoo-runtime::fracture_debris`.
- `attach_pair` activates both entities returned by `FractureRuntimeSystem::split_entity_by_plane`; it rolls back the first registration if the second fails.
- Each piece owns independent linear velocity, gravity scale, age/lifetime, sleep state, and optional visual-only angular velocity.
- The collider uses a conservative cube derived from the fragment's local bounding sphere and a matrix 1/∞-norm upper bound on world scale, including nested non-uniform transforms and shear. It collides with existing `StaticBlocker` AABBs and the configured custom floor; it does not collide dynamically with other debris.
- `step` must be called by the host runtime/editor fixed-step loop. Stage 3 is therefore implemented as a reusable runtime adapter, but the fracture trigger and fixed-step call site are not yet wired into Play/VM.
- Added tests for floor settling and independent fragment velocity. Cargo execution and visual runtime acceptance are still pending; do not mark the Stage 3 exit verified until those tests pass and a two-piece runtime smoke test succeeds.

**Exit:** pending Cargo verification and runtime integration/smoke test: two sliced cube pieces fall/slide onto a floor and stop or slide using cheap AABB collision, on targets without Jolt.

### Stage 4 — Physics-aware cutting for every source body type

This stage begins with the existing two-fragment plane slice. It is not limited to
objects that were originally created as dynamic rigid bodies. The fracture service
must classify the source physics representation, detach/rebuild it safely, and assign
an explicit simulation policy to each generated segment.

#### Source body support

- [ ] **Static physics body:** remove the source collider after successful geometry
  generation; create static convex colliders for segments that remain anchored, or
  dynamic convex bodies for segments selected to detach.
- [ ] **KinematicCustom:** remove the source AABB collider and register the resulting
  segment colliders with the lightweight custom debris adapter or static-blocker path.
  Keep this separate from real rigid-body physics.
- [ ] **Jolt Kinematic body:** remove the original Jolt body and rebuild each segment
  using convex hull colliders, with the selected Static/Kinematic/Dynamic result policy.
- [ ] **Dynamic Jolt rigid body:** capture source linear/angular velocity before removal;
  create convex segment bodies and transfer the source motion. Include the rotational
  velocity contribution at each segment center so the pieces do not all inherit an
  identical linear velocity.
- [ ] **No physics body:** preserve the existing visual-only slicing path unchanged.

#### Segment result policies

- [ ] **Anchored base + detached pieces:** allow a designated segment (for example,
  the tree stump/root) to remain static at its original world placement while the
  detached segment(s) become dynamic convex rigid bodies.
- [ ] **All segments dynamic:** create a dynamic convex rigid body for every generated
  segment.
- [ ] **Explicit per-segment motion:** keep the policy independent from the source
  motion type; a static source may produce dynamic debris, and a dynamic source may
  produce a selected anchored segment.
- [ ] Preserve source material, visibility, parent-space placement, mass/restitution
  settings where meaningful, and deterministic segment identity.

#### Safety and transaction rules

- [ ] Generate and validate all fragment meshes and convex hull inputs before removing
  the original collider/body.
- [ ] If any segment collider cannot be created, roll back newly created bodies and
  leave the original source body and visible mesh intact.
- [ ] Never use a concave triangle mesh as a dynamic debris collider. Use a convex hull
  per segment; compound convex decomposition can be considered later.
- [ ] Ensure every source and fragment body is removed exactly once during fracture
  rollback, Play Stop, source deletion, and scene teardown.
- [ ] Keep Jolt feature-gated; the no-Jolt build must retain visual slicing and the
  KinematicCustom lightweight path without pretending to provide rigid-body dynamics.

**Exit:** the existing two-piece cut works for Static, KinematicCustom, Jolt Kinematic,
and Dynamic Jolt sources, with both anchored-base/detached and all-dynamic policies.
The original body is never lost on a failed conversion.

### Jolt convex-body implementation details

- [ ] Convert each closed fragment mesh into a convex collision shape using existing Jolt integration.
- [ ] Create dynamic bodies using fragment centroid/pivot and a reasonable mass estimate.
- [ ] Transfer initial linear velocity from the fracture event; add optional angular impulse based on explosion origin or slice direction.
- [ ] Ensure collision filters, friction, restitution, sleeping, body removal, and scene teardown are correct.
- [ ] Verify transform synchronization from Jolt back to render instances.
- [ ] Add native tests for two convex halves falling, colliding with ground and each other, and settling.
- [ ] Keep this path feature-gated/optional; no C++ Jolt dependency in Web runtime.

**Exit:** the same two-piece slice can use Jolt for natural rotation and convex collisions on supported native targets.

### Stage 5 — Explosion fragmentation

- [ ] Add deterministic fracture patterns (initially plane/radial cuts) with a configurable fragment budget.
- [ ] Generate multiple chunks from the source mesh with bounded work and clear failure reporting.
- [ ] Apply explosion impulses based on chunk centroid, distance, falloff, and deterministic variation.
- [ ] Add safety limits: maximum fragments per event, maximum generated vertices, minimum chunk volume, and maximum concurrent simulated chunks.
- [ ] Reuse the same custom and Jolt simulation adapters from earlier stages.

**Exit:** an explosion can fragment a supported mesh into a controlled number of chunks without unbounded allocations or frame stalls.

### Stage 6 — Arbitrary mesh support and robustness

- [ ] Extend from the cube test to closed manifold static meshes with arbitrary topology.
- [ ] Handle multiple disconnected components, holes, coplanar triangles, near-zero edges, and precision tolerances.
- [ ] Define explicit behavior for open/non-manifold meshes (reject, partial visual-only result, or user-selected fallback).
- [ ] Preserve supported vertex streams/material sections and generate cap material assignment.
- [ ] Add stress tests and performance benchmarks for dense meshes and many fragments.

**Exit:** supported mesh classes and limitations are documented; failures are safe and diagnosable.

### Stage 7 — Editor, VM, persistence, and networking

- [ ] Add editor controls only after runtime APIs stabilize: slice plane preview, explosion/fracture settings, fragment budget, and simulation mode.
- [ ] Expose VM nodes for Slice Mesh and Explode/Fracture Mesh; nodes call runtime services and contain no geometry algorithms.
- [ ] Persist small settings and deterministic seeds only; keep generated geometry in assets/internal cache.
- [ ] Define stable fragment identity and replication policy before networking fracture events. Prefer replicating the deterministic event (source stable ID, seed, plane/explosion parameters) when all peers can reproduce the same geometry; otherwise replicate fragment transforms/state or a cached asset reference.
- [ ] Add lifecycle handling for scene reload, source deletion, runtime stop, and network despawn.

**Exit:** fracture can be triggered from editor and VM, survives project save/load where appropriate, and has a documented multiplayer strategy.

## First vertical-slice acceptance test

1. Load a cube mesh.
2. Slice it with a plane through its center.
3. Render two watertight halves in their original combined position.
4. Enable cheap mode: both halves fall and collide with a floor using AABB movement.
5. Enable Jolt mode on native: both convex halves fall, rotate, collide, and settle naturally.
6. Stop/restart Play: no leaked bodies, fragment entities, or stale render resources.

## Non-goals for the foundation

- No full general-purpose rigid-body replacement inside `voodoo-core`.
- No arbitrary concave dynamic collision meshes; use convex hulls or later compound convex decomposition.
- No GPU fracture solver in the first stages.
- No large geometry blobs in project JSON.
- No editor UI before the geometry/runtime vertical slice is proven.
- No promise that every malformed or open mesh can be physically sliced.

## Agreed implementation scope — physics cutting and object explosion

The following six implementation tasks are the active scope for the 1.0.0
destruction milestone. Tasks 1–3 establish physics-aware cutting; tasks 4–6 complete
multi-piece object explosion and its selectable debris simulation.

1. **Physics-body replacement:** extend the existing fracture pipeline so geometry is
   fully generated and validated before the original physics body is removed. Body
   creation must be transactional: on failure, remove partial replacements and keep
   the original source intact.
2. **All source body types:** support Static, KinematicCustom, Jolt Kinematic, and
   Dynamic Jolt sources. Preserve source motion where meaningful, including angular
   velocity contribution at each fragment center for dynamic sources.
3. **Three result policies, independent of source type:**
   - **Anchored + detached:** keep a selected segment (such as a tree stump) static
     while detached segments become dynamic convex rigid bodies.
   - **All dynamic:** every resulting segment receives its own convex rigid body.
   - **KinematicCustom:** use the lightweight AABB debris adapter instead of full
     rigid-body simulation. This is an explicit simulation choice, not a claim of
     Jolt-equivalent physics.
4. **Deterministic multi-piece geometry:** extend the two-piece plane slicer into
   repeatable multi-segment fracture patterns with a seed, fragment budget, minimum
   volume, and bounded vertex/work limits. Preserve watertightness for supported
   closed meshes and reject unsupported results safely.
5. **VM-owned Explode Mesh action:** add a distinct graph node/bytecode/VM host action
   that targets an entity, fractures its mesh into multiple segments, chooses one of
   the result policies above, and launches the pieces radially. Return the number of
   generated fragments. Keep **Volumetric Explosion** as the separate force field
   that affects already-existing debris.
6. **Lightweight debris mode:** complete KinematicCustom simulation for generated
   explosion pieces, including collision against existing blockers, sleep/lifetime,
   deterministic impulse setup, and Play/Stop/scene teardown cleanup. Native Jolt
   convex simulation remains available when full rigid-body behavior is selected.

All three result policies must be supported; KinematicCustom is not a replacement for
the Jolt path. Geometry generation, physics conversion, and debris motion remain
separate layers. The editor-owned scene and visual-script workflow is the primary
authoring and acceptance path.

## Partial controlled ragdoll extension

Character ragdolls triggered by the same Volumetric Explosion field are tracked in
[partial-controlled-ragdoll.md](partial-controlled-ragdoll.md). This is a separate
character-body workflow: only configured body parts whose bounds overlap the field
become physics-driven; unaffected parts remain animated/controlled. The first GLB
milestone is rigid-part node hierarchies because current GLB import does not yet load
skinning weights or inverse-bind matrices. Do not confuse this with mesh-fragment
debris or claim general skinned-character support until that importer work is complete.

## Skinned GLB character fracture extension

Skeletal character cutting is tracked in
[partial-controlled-ragdoll.md](partial-controlled-ragdoll.md). A humanoid cut must
produce two independently valid character objects, each with a remapped skeleton,
skin/joint bindings, inverse-bind matrices, and its own animation/physics ownership.
A mesh-only split that leaves both halves bound to the original skeleton is not a
complete character cut.

Use the Voodoo Standard Humanoid semantic profile with a Mixamo-compatible default
mapping, while dynamically discovering and allowing remapping of actual source bones.
After a cut or impact, expose per-part animation policies: preserve full animation,
reduce influence, fade influence over time, or release immediately to physics. Physics
must own transforms for dynamic ragdoll parts so animation cannot overwrite them.

This is a staged extension beyond ordinary rigid-mesh fracture. The current GLB importer
does not yet load skin weights/joint indices/inverse-bind matrices, so skinned character
cutting is not implemented or accepted as working until the importer, two-skeleton
partition, animation playback, and physics handoff all pass dedicated tests.

## Verification gate

Run `cargo test -p voodoo-gltf fracture`, `cargo test -p voodoo-runtime fracture`,
graph compiler/VM tests, and editor Play-mode acceptance checks. Verify Static,
KinematicCustom, Jolt Kinematic, and Dynamic Jolt sources; anchored + detached and
all-dynamic outcomes; multi-piece Explode Mesh; and KinematicCustom/Jolt simulation.
Record actual results here. Do not mark a task complete until its tests and runtime
acceptance checks pass.
