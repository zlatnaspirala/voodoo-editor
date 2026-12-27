# Animation VM and Video Material Architecture

Status: active implementation / architecture contract

This document defines the shared runtime design for named skeletal animation playback, video textures, camera capture, and scene-object sub-script access. Video foundations are implemented in stages; native Windows webcam capture and Editor camera-target selection are now wired into the Editor path and require Windows build plus device-level verification.

## Goals

- Expose imported GLTF animation clips to the visual-script VM by clip name.
- Support Play, Stop, Pause, Resume, Loop, and playback speed without restarting playback on every VM tick.
- Resolve animation targets consistently for the main VM and entity-attached sub-script VMs.
- Keep playback advancement in the engine update loop, not inside VM command execution.
- Add reusable video sources and video textures that can feed a dedicated Video Material.
- Support native video files, browser video files, webcam capture, and camera render targets through one source abstraction.
- Keep editor-only asset inspection and controls out of standalone runtime builds.

## Animation design

### VM-facing commands

The first usable node should be `Animation Control` with:

- Target scene entity (entity/slot input, defaulting to the owning entity in a sub-script).
- Clip name (string input; editor can provide a dropdown from clips available on the target imported model).
- Action: Play, Stop, Pause, Resume.
- Loop (boolean) and Speed (float, clamped to a safe positive range).
- Optional normalized start position.

Commands execute only when the node's Exec input fires. They enqueue/update playback state; they never sample transforms or decode assets inside the VM hot path.

### Runtime ownership

- Imported clips remain immutable shared data.
- Playback state is per target model instance, not stored in the clip.
- A playback record contains clip identity, elapsed playback time, speed, loop mode, and playing/paused state.
- The engine update advances playback once per frame and samples only active playback records.
- Stop restores the model's imported bind/rest pose where supported; it must not leave a stale pose from the last sampled frame.
- Replaying the same clip is an explicit command and resets its playback cursor only when requested.
- Sub-script commands resolve their implicit target from the VM's active scene-entity context. An explicit Target pin overrides that context.
- Main VM commands must use an explicit target; they must never silently animate entity slot zero.

### Clip lookup

Use imported GLTF clip names as stable user-facing identifiers, but handle duplicate names within one asset by retaining an internal asset/clip identity. The editor dropdown is a convenience only: serialized graphs must retain a stable string/ID and remain valid if the asset is temporarily unavailable.

## Video source and material design

### Current implementation checkpoint (2026-12-27)

- Windows MP4 playback uses a Media Foundation Source Reader worker and uploads decoded frames into the renderer-owned persistent RGBA8 VideoTexture.
- Windows webcam capture now uses Media Foundation device enumeration and a Source Reader worker. The optional device ID accepts a numeric device index or a case-insensitive friendly-name match; an empty ID selects the first available camera.
- File and webcam sources share the same bounded frame channel and GPU upload path. Switching file/device source or MP4 loop mode restarts the provider; stale source materials are disabled before the new provider is attached.
- Scene-camera render targets are rendered by the renderer's existing compatibility camera pass. The Assets inspector now offers the actual non-empty target names present in the scene instead of relying on the placeholder `camera_main`.
- The renderer currently supports one active native live VideoTexture source and one shared camera-target sampling slot per frame. Multiple materials may share each active source/target; independent simultaneous feeds remain a follow-up.
- These native additions are not considered verified until the Windows CI build and a physical webcam test pass. Browser capture remains on its existing browser bridge path.



Do not make a material own a decoder, camera device, or browser media element. Separate the pipeline:

`VideoSource -> VideoTexture -> VideoMaterial -> Mesh material slot`

### VideoSource

A source is a runtime-managed producer with a stable ID and lifecycle:

- File source: MP4 initially; decoder backend is platform-specific.
- Webcam source: native capture on desktop; browser MediaDevices with explicit permission on HTML5.
- Render source: texture produced by a scene camera.
- Playback controls and source status live on the source, not on each material instance.

### VideoTexture

- Owns/references the GPU texture and its dimensions/format.
- Updates only when a new decoded/captured frame is available.
- Handles resize/reallocation safely when source dimensions change.
- Shares frames across all materials referencing the same source.
- Uses the renderer's existing texture upload and bind-group lifetime rules; do not create bind groups every frame.

### VideoMaterial

A dedicated material asset references a VideoSource ID and standard material parameters (base tint, emissive, alpha/opacity, UV transform, and optional unlit mode). It is assignable to any mesh material slot. Multiple meshes may share one VideoMaterial/source.

### Platform boundary

Define a small source-provider interface in runtime and provide platform adapters:

- Native desktop decoder/capture provider.
- Emscripten/browser provider using HTML video and MediaDevices APIs.
- Camera render-target provider using the existing renderer/RHI.

The renderer consumes VideoTexture uniformly; it must not know whether a frame came from MP4, webcam, or another camera.

## Camera VM surface

Camera controls should be a separate node family, not hidden inside Video Material:

- Get Active Camera / Set Active Camera.
- Set FOV and camera mode.
- Get camera transform.
- Set camera render target.
- A camera render target can be selected as a VideoSource for a Video Material.

Camera render targets must have explicit ownership, dimensions, update cadence, and feedback-loop protection. Sampling a camera target from the same camera's active render pass must be rejected or safely resolved to the previous completed frame.

## Implementation sequence

1. **Animation VM:** add bytecode, compiler node definitions, VM dispatch, playback state, update-loop sampling, and editor clip-name dropdown.
2. **Sub-editor integration:** verify implicit owner resolution and explicit target override for main and sub-script VMs.
3. **Video source contract:** add source IDs, lifecycle/status, native/browser provider interfaces, and tests using a deterministic fake source.
4. **Video Material asset:** serialization, asset registry/inspector, renderer texture binding, and mesh assignment.
5. **Camera integration:** camera render targets as video sources, camera VM nodes, and native/HTML5 validation.

## Acceptance checks

- Triggering Play from OnStart starts one named GLTF clip exactly once.
- OnTick does not reset the clip cursor.
- Pause freezes the cursor; Resume continues; Stop clears playback state and restores a predictable pose.
- Loop and non-loop playback behave deterministically at clip boundaries.
- Two model instances can play the same clip independently at different speeds.
- A sub-script animates its owning entity without an explicit target; an explicit target pin overrides it.
- A video source can feed multiple meshes without duplicating decode/capture work.
- Browser camera access is permission-gated and reports denied/unavailable states without crashing.
- Camera render targets can be sampled by another object's Video Material without a same-pass feedback loop.
- No per-frame bind-group creation/destruction or editor-only dependency is introduced into the standalone runtime.
