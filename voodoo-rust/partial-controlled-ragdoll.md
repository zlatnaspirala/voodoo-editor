# Partial Controlled Ragdoll — Implementation Plan

Status: **Design locked; runtime implementation pending**  
Branch: `dev`  
Owner: editor/runtime workflow

## Goal

A character imported from GLB remains animated and controlled during normal gameplay.
When an explosion affects the character, only configured body parts inside the explosion
volume become physics-driven. Unaffected body parts and the character controller remain
under animation/gameplay control. The character can later recover to animation/control.

This is a partial ragdoll, not a one-way conversion of the entire character.

## Explosion interaction

The existing **Volumetric Explosion** remains the gameplay trigger and keeps its
Origin, Radius, Strength, and Upward Bias inputs.

When the VM executes the node:

1. Test registered ragdoll body-part bounds against the explosion sphere.
2. Ignore parts outside the radius and parts excluded by the ragdoll profile.
3. For affected parts, blend/switch from animation-driven kinematic motion to dynamic
   Jolt rigid-body motion.
4. Apply a distance-falloff impulse at each affected part's center. Add a torque/angular
   response where the physics API supports it.
5. Keep unaffected parts animated and keep the character root/controller stable unless
   the profile explicitly allows root release.
6. Optionally recover affected parts after a configurable delay or explicit VM action.

The overlap test must use body-part bounds, not just the character root position. This
allows an explosion to hit an arm or leg while the torso/root is outside the sphere.

## Character rig contract

A ragdoll profile maps GLB hierarchy nodes to body parts and links:

- Stable node/entity reference (prefer node path/name plus imported node index).
- Body shape and local collider dimensions (capsule for limbs, box/capsule for torso,
  sphere for head).
- Mass and collision layer.
- Parent/connected body and joint/link settings.
- Per-part behavior: Animated, RagdollOnImpact, AlwaysDynamic, or Protected.
- Optional root/hip ownership and recovery settings.

Do not infer a complete anatomical rig from arbitrary mesh names. The editor must allow
the user to map/configure the relevant nodes, with sensible presets only as a helper.

## Voodoo Standard Humanoid rig profile

Provide a built-in **Voodoo Standard Humanoid** semantic rig profile with a
Mixamo-compatible mapping preset. Mixamo is the reference naming convention for the
default preset, not a hard dependency and not the only accepted skeleton.

The importer/editor must keep dynamic access to the actual GLB skeleton:

- Enumerate skin joints, hierarchy paths, parent indices, inverse-bind matrices, and
  animation channels from the asset at import time.
- Resolve semantic roles through configurable aliases and hierarchy relationships;
  never assume a fixed bone index or rely only on exact Mixamo names.
- Allow users to map a non-Mixamo rig to the same semantic roles and save that mapping
  with the character asset/profile.
- Preserve unknown/additional bones. A humanoid profile is a useful standard layer over
  the source skeleton, not a destructive skeleton conversion.
- Keep source node/joint identity stable across import, reimport, and runtime instances.

Suggested semantic groups include root/hips, spine chain, chest, neck, head, left/right
clavicle, upper arm, forearm, hand, upper leg, lower leg, and foot/toes. Fingers and
facial bones can be optional groups.

## Skeletal character cutting — two independent characters

A future GLB character cut must split the **skinned surface and its skeleton together**.
The result is not just two mesh fragments attached to the original skeleton. Each side
must become an independently valid character object with its own mesh/skin binding,
skeleton subset, animation binding, and physics ownership.

The planned pipeline is:

1. Evaluate the cut plane in character-local or world space using a stable pose snapshot.
2. Clip the skinned triangles against the plane, interpolate positions, normals, UVs,
   and skin weights at new intersection vertices, and create a closed cut surface.
3. Partition the joint graph according to vertex influence and the cut-side ownership.
   Preserve required ancestor chains; duplicate boundary/bridge joints when both
   resulting characters need them. Never leave a vertex referencing a missing joint.
4. Build two independent skin definitions with remapped JOINTS indices, normalized
   WEIGHTS, their own inverse-bind matrices, and consistent bind-space transforms.
5. Produce two independent GLB-derived character entities, each with its own skeleton
   and animation channels. Retain the original character only if the operation fails;
   replace it only after both outputs validate.
6. Assign physics/ragdoll profiles independently to both outputs. Each can remain
   animated, become partially ragdolled, or become fully dynamic according to policy.

Cut-cap vertices need an explicit skinning policy (for example, bind to a selected
boundary joint or a generated cut-root joint). This must be configurable and tested;
simply copying arbitrary neighboring weights can cause twisting or visible gaps.

The first version should support a controlled set of humanoid cuts (for example, a
torso/waist separation or limb detachment) with validated cut planes and a clear
minimum-separation rule. Arbitrary cuts through any joint chain are a later extension.
Do not advertise generic skeletal slicing until both generated skins and their
animation playback pass validation.

## Animation influence policy after a cut or impact

Animation should be a per-character/per-body-part policy, not a single global on/off
switch. Expose these modes:

- **Preserve animation:** continue the source animation at full influence on the part.
- **Reduced influence:** blend animation toward physics/procedural pose using a strength
  from 0.0 to 1.0. The strength represents animation influence, not physical impulse.
- **Fade over time:** reduce animation influence from its current value to a target over
  a configured interval.
- **Immediate release:** set animation influence to zero at the event and transfer
  transform ownership to physics immediately.
- **Timed release/recovery:** schedule a transition after a delay or over a duration,
  with explicit start/end influence values.

For a body part currently owned by a dynamic physics body, the animation sampler must
not overwrite the physics transform. Blend animation as a kinematic target or pose
constraint only while the selected mode permits it. Define deterministic ownership
priority for animation, controller, and physics to avoid transform fighting.

The cut event and explosion event may select different policies. For example, a cut can
preserve animation on both separated characters, while an explosion can fade animation
strength on nearby limbs and release them into ragdoll. These settings belong to the
character/ragdoll profile and can be overridden by the VM action.

## First implementation scope

- Native Jolt path first: use real dynamic bodies and a constrained multi-body rig.
- Begin with a small set of named body parts (pelvis, chest, head, upper arms, thighs)
  and distance/spring constraints as the initial stable prototype. Upgrade to proper
  joint constraints (hinge/cone/twist limits) when the physics bridge exposes them.
- Keep unaffected character parts under the existing GLB animation system.
- Add per-entity animation suppression/blending for the body parts currently owned by
  physics. Physics must win transform ownership while a part is ragdolled.
- Re-enable animation only after a deliberate recovery transition; do not let the
  animation sampler overwrite a live dynamic body every frame.
- Use the same VM explosion volume and falloff as other eligible debris, but keep
  character ragdolls in their own runtime collection and lifecycle.
- On Play Stop, scene unload, or character deletion, remove all ragdoll bodies/links and
  restore the character's pre-Play animation/control state.

## GLB compatibility gate

The current GLB importer creates node hierarchy and animation channels, but does not
yet import skin joint indices, vertex weights, inverse-bind matrices, or skin
associations. Therefore the first physical-ragdoll path remains a **rigid-part GLB**.
Full skinned-character ragdoll and skeletal cutting require the importer work described
above. Do not claim arbitrary skinned GLB ragdolls or cuts work before this is implemented.

## Safety and simulation rules

- Jolt ragdolls are available only on targets/builds with the Jolt backend.
- KinematicCustom remains a lightweight AABB mover and is not a jointed ragdoll solver.
- A no-Jolt build must safely leave the character animated or use an explicitly selected
  visual-only fallback; never advertise physical ragdoll behavior there.
- Explosion impulses must be bounded and deterministic for a given event/seed.
- The root/controller must not fight physics while root release is enabled.
- All bodies and constraints must be removed exactly once on reset/teardown.

## Acceptance test

1. Import a rigid-part GLB character with a hierarchy and an animation clip.
2. Play the animation while moving the character controller.
3. Trigger Volumetric Explosion near one arm: only the arm and configured connected
   parts become physics-driven; legs/root and other unaffected parts keep animating.
4. Trigger an explosion near the whole character: configured parts ragdoll together.
5. Recover: affected parts blend/return to the animated pose without a transform pop.
6. Stop/restart Play and unload the scene: no stale bodies, constraints, or animation
   suppression remains.
7. Verify a no-Jolt build degrades safely and does not claim physical ragdoll support.

## Implementation order

1. Importer/authoring metadata for mapping rigid-part GLB nodes to ragdoll parts.
2. Ragdoll profile/runtime registry and per-part animation ownership mask.
3. Jolt body creation and joint/link lifecycle.
4. Explosion-volume overlap and impulse dispatch from the existing VM host.
5. Recovery, Play/Stop cleanup, tests, and an editor-owned acceptance scene.
6. Later: skinned GLB support (JOINTS/WEIGHTS/inverse bind matrices) and proper joint
   limits once the native bridge exposes them.
