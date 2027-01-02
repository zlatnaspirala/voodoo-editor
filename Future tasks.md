# Future Tasks — Procedural SDF Rendering and Effects

## Vision

Build an original, first-party **Voodoo SDF (signed distance field) subsystem** for procedural rendering, animated 3D text, and a future family of visual effects.

The first deliverable is a proper **3D Text scene entity**. Animated and morphing text will be its showcase capability. The same reusable foundation should later support effects such as fire, smoke, and other procedural or volumetric effects.

This is an independent Voodoo Rust implementation. Do not copy or port source code from third-party projects with unclear or incompatible licensing. Implement the mathematics and architecture independently and retain Voodoo Rust's existing licensing.

## Architectural principles

- Keep the SDF renderer as a distinct rendering capability that integrates with the existing renderer; do not replace the mesh renderer.
- Ordinary meshes, conventional text, and SDF effects must coexist in the same scene.
- Separate reusable SDF evaluation/composition from effect-specific rendering. Surface SDF text and volumetric fire have different rendering needs, even if they share fields, animation, GPU resource management, and compositing infrastructure.
- Keep runtime functionality in runtime/shared engine crates. Editor UI must not become a runtime dependency.
- Expose user-facing functionality through VM nodes. Editor controls may configure and inspect it, but the VM and engine own the actual behavior.
- Avoid per-frame creation/destruction of render resources or bind groups. Reuse GPU layouts, pipelines, and buffers; update only the data that changes.
- Keep small configuration and scene settings in project data. Store fonts, generated glyph distance data, caches, and other bulk data as regular assets or internal assets, not embedded data blobs in project JSON.
- Design for native and web targets, respecting the capabilities and limitations of each backend.

## Target subsystem responsibilities

The exact crate boundaries should be decided after inspecting the current workspace, but responsibilities should remain separated:

- **SDF core:** distance functions, primitive representations, transforms, coordinate spaces, and field evaluation.
- **SDF operations:** union, smooth union, subtraction, smooth subtraction, intersection, and other useful composition operators.
- **SDF text:** font asset handling, glyph distance generation/import, text layout, glyph placement, extrusion, bevel, and text field evaluation.
- **SDF animation:** time-driven deformation, parameter animation, text transitions, morphing, dissolve, and optional particle-style transitions.
- **SDF effects:** effect-specific field/density generation and behavior for future effects such as fire and smoke.
- **SDF renderer:** GPU buffers, shader/pipeline management, raymarching or other appropriate evaluation strategies, lighting, depth integration, and compositing.

These are responsibility boundaries, not a mandate to create one crate per folder. Choose crate placement to fit Voodoo Rust's existing architecture.

## Stage 1 — SDF core and renderer foundation

- [ ] Inspect the current Voodoo renderer, render graph/pass architecture, material system, asset system, and VM integration points before implementation.
- [ ] Define the SDF data model and coordinate-space conventions.
- [ ] Implement and test foundational distance functions and transforms.
- [ ] Implement composition operations: union, smooth union, subtraction, smooth subtraction, and intersection.
- [ ] Establish reusable GPU layouts, pipelines, and buffer ownership; avoid rebuilding bind groups every frame.
- [ ] Implement a minimal SDF surface rendering path and integrate it with scene depth and existing rendering.
- [ ] Validate transform behavior, camera movement, clipping, depth ordering, and multiple SDF objects.
- [ ] Establish performance limits and a strategy for bounding volumes / early rejection so field evaluation does not blindly run across the entire screen.

**Exit condition:** a simple SDF object renders correctly alongside ordinary Voodoo meshes on supported targets, with a reusable and measured rendering foundation.

## Stage 2 — First-class 3D Text scene entity

- [ ] Add a proper 3D Text entity/component to the scene model, not merely a one-off drawing helper.
- [ ] Support text content, font asset reference, alignment, spacing, line height, and layout.
- [ ] Support world transform, depth/extrusion, bevel, and edge smoothness.
- [ ] Support material properties including base color and emission, with further shading properties as appropriate.
- [ ] Choose a font-to-SDF workflow. Prefer generated/cached glyph distance assets or another reusable glyph representation over regenerating all glyph data every frame.
- [ ] Support multiple glyphs, words, lines, and Unicode/font fallback according to the engine's font pipeline.
- [ ] Persist only compact text/entity settings in project data; keep font and generated bulk data in assets/internal assets.
- [ ] Ensure entity selection, transform tools, hierarchy, serialization, reload, and runtime packaging work correctly.

**Exit condition:** users can create, save, reload, transform, and render 3D text as a normal scene entity.

## Stage 3 — Text appearance and rendering quality

- [ ] Implement extrusion/depth and controllable bevel profiles.
- [ ] Add smooth edges and stable glyph spacing at different scales and viewing distances.
- [ ] Integrate text with scene lighting and depth; investigate shadows and reflections where compatible with the renderer.
- [ ] Support material and emission controls without creating per-frame GPU resources.
- [ ] Evaluate quality/performance trade-offs for close-up text and large text in the scene.

**Exit condition:** static SDF text is a production-usable alternative for suitable 3D text use cases, while conventional text remains available where it is more appropriate.

## Stage 4 — Animated and morphing text

- [ ] Add time-based deformation controls: wave, twist, noise/displacement, inflation, melting, and other reusable deformation operators.
- [ ] Animate material parameters such as color and emission.
- [ ] Support controlled transitions between text states.
- [ ] Design glyph correspondence / transition rules so unrelated glyph distance fields do not produce uncontrolled intermediate shapes.
- [ ] Add dissolve and optional particle-breakup transitions as separate effect modes.
- [ ] Ensure animation is deterministic where required and can be driven by VM/time inputs.
- [ ] Profile CPU and GPU costs; cache static glyph data and update only animated parameters/data.

**Exit condition:** text can be animated and transitioned through authored parameters and VM control without rebuilding the font/glyph representation every frame.

## Stage 5 — VM and Editor integration

- [ ] Add VM nodes for creating/referencing SDF text and setting text, font, material, and layout properties.
- [ ] Add VM nodes for deformation, morph/transition, dissolve, and animation control.
- [ ] Define clear lifecycle semantics for creating, updating, and removing runtime SDF entities.
- [ ] Add Editor inspectors and useful visual controls for the text entity and its animation settings.
- [ ] Keep the feature usable at runtime without Editor dependencies.
- [ ] Add example scenes and documentation for static, animated, and morphing text.

**Exit condition:** SDF text is a normal engine workflow, controllable both through scene properties and visual scripting.

## Stage 6 — Procedural effects family: fire first

- [ ] Define a reusable effect interface for parameters, time, transforms, bounds, GPU resources, and compositing.
- [ ] Implement fire as a volumetric density/emission effect rather than forcing it into the surface-text renderer.
- [ ] Add controls such as heat, density, emission, turbulence, and wind.
- [ ] Add VM nodes to spawn and control fire effects.
- [ ] Reuse shared SDF/procedural-field, animation, GPU-resource, and compositing infrastructure where appropriate.
- [ ] Profile fill rate, raymarch step counts, and quality scaling.

**Exit condition:** a controllable fire effect works in a scene and through VM nodes, using the shared effects infrastructure.

### Fire implementation breakdown

#### Fire Stage 1 — renderer and runtime foundation

- [x] Inspect the existing renderer pass sequence, HDR/depth targets, post-processing boundary, and RHI resource APIs.
- [x] Inspect the existing GPU particle pass and runtime-owned fluid lifecycle as examples of persistent GPU resources and scene-driven runtime ownership.
- [x] Identify the initial integration boundary: fire is a dedicated volumetric render pass, not a surface-text/SDF glyph pass.
- [x] Define a compact, validated `FireVolumeSettings` model for heat, density, emission, turbulence, wind, and spherical local bounds.
- [x] Define stable create/update/remove ownership for fire instances, with one shared GPU pipeline and persistent per-volume uniform buffers/bind groups.
- [x] Specify depth-tested additive HDR compositing before tone mapping/post-processing.
- [x] Define a conservative spherical bound and a fixed 48-step raymarch budget with early rejection outside the volume.

**Stage 1 implementation (dev):**

- Added `voodoo-render::FireVolumePass` and the procedural `fire_volume.wgsl` shader.
- `VoodooRenderer::set_fire_volume` creates or updates a volume; `clear_fire_volume` releases its resources. The shader/pipeline are shared, while each volume owns a persistent parameter buffer and bind group so updating one instance cannot overwrite another instance's values in the same submitted frame.
- The pass raymarches a procedural flame density field, adds emission into scene HDR, writes the first emissive sample's depth, and runs immediately before post-processing.
- Settings validation rejects non-finite values and clamps unsafe ranges. Unit tests cover settings validation and WGSL parsing/validation.
- Current limitation: the first prototype uses a fullscreen triangle and sphere-ray rejection. Depth testing rejects fire behind opaque geometry, but the ray is not yet clipped against opaque scene depth throughout the volume; intersecting foreground geometry can therefore reveal a later-stage compositing limitation. The Tier 3 compatibility renderer returns an explicit unsupported error.
- This is renderer infrastructure only: no scene entity or VM spawn/control node is wired yet. Fire remains inactive until the runtime/VM registers a volume.

**Inspection findings (dev):**

- `voodoo-render::RenderGraph` currently records named pass execution; the actual pass order is authored in `VoodooRenderer`.
- The renderer already owns HDR and scene-depth targets. Fluid particles are drawn into the active HDR target with the scene depth target, after the reflection/splat work and before the post-processing pipeline.
- `FluidParticlePass` is a useful resource-lifetime reference: it creates its shader, pipeline, parameter buffer, and persistent bind groups once, then updates only small draw parameters and selects the active GPU state while rendering.
- `FluidRuntimeSystem` demonstrates the intended ownership split: runtime owns per-scene-instance settings and transient GPU simulation resources, while the renderer owns render-pass resources. Attach/remove paths explicitly create and release those resources.
- The RHI exposes render and compute passes, storage/uniform buffers, textures, and shader/pipeline creation. Backend capability checks will be needed before choosing storage-buffer or compute-dependent techniques.
- Fire should use a dedicated bounded volumetric pass with depth-aware HDR compositing. It must not be forced into the surface-text renderer or implemented as a large collection of ordinary particle meshes.

**Exit condition:** the fire settings/instance contract, render-pass placement, resource ownership, bounds strategy, and backend fallback are agreed before adding fire shaders or scene/VM APIs.

#### Fire Stage 2 — first visible volumetric prototype

- [ ] Render one bounded fire volume with a deterministic procedural density field and emission.
- [ ] Integrate scene depth and HDR compositing; verify correct occlusion with ordinary meshes.
- [ ] Add time-driven motion without per-frame GPU resource creation.
- [ ] Add a minimal editor-owned test scene and profile desktop GPU cost.

**Exit condition:** one stable, visible fire volume renders alongside normal scene geometry and respects scene depth.

## Stage 7 — Further effects and advanced composition

- [ ] Investigate smoke, fog, and other volumetric effects.
- [ ] Support composition between SDF surfaces and effect volumes where useful.
- [ ] Investigate destruction, dissolving, and procedural surface transitions.
- [ ] Explore SDF-driven collision/boundary integration with physics and future fluid simulation, without coupling the renderer to a specific physics backend.
- [ ] Add scalable quality settings, bounds/acceleration strategies, and platform-specific fallbacks.

## Initial VM node concepts

### SDF text
- Create / reference SDF Text
- Set Text
- Set Font
- Set Text Material
- Set Text Layout
- Set Extrusion / Bevel
- Deform Text
- Morph Text
- Dissolve Text
- Set Text Animation Parameters

### Future effects
- Spawn Fire Effect
- Set Heat / Density / Emission
- Set Wind / Turbulence
- Spawn or Control Smoke Effect

Names and exact pin contracts should be finalized against the existing VM conventions during implementation.

## Validation checklist

- [ ] Static SDF and mesh objects render together correctly.
- [ ] Scene save/load preserves text settings and asset references.
- [ ] Runtime package works without Editor UI dependencies.
- [ ] VM can create and control effects without requiring Editor-only code.
- [ ] GPU resources are reused and not recreated unnecessarily per frame.
- [ ] Native and web targets are tested independently; unsupported features have explicit fallbacks.
- [ ] Performance is profiled on both desktop and lower-capability hardware.
- [ ] Example projects and user-facing documentation are included as stages become complete.

## First implementation task

Start with **Stage 1: inspect the existing Voodoo Rust renderer and define the smallest end-to-end SDF surface prototype**. Do not begin by implementing every planned effect or by copying another engine's source. Once the foundation is proven, make the 3D Text entity the first user-facing feature.
