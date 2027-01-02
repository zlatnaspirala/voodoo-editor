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
import skin joint indices, vertex weights, inverse-bind matrices, or skin associations.
Therefore the first usable character path is a **rigid-part GLB** whose body-part meshes
are separate nodes in the hierarchy. A conventional single skinned mesh cannot yet be
split into independently simulated body parts.

A later skinned-character stage must import JOINTS/WEIGHTS and inverse-bind matrices,
then provide a controlled way to blend or transfer skinned vertices to physics-driven
bones. Do not claim arbitrary skinned GLB ragdolls work before this is implemented.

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
