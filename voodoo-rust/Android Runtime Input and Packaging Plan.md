# Android Runtime Input and Packaging Plan

## Goal

Bring the standalone Android Runtime closer to desktop gameplay while preserving the shared Runtime architecture. Keep platform-specific input adapters thin, and avoid adding Editor dependencies to packaged games.

## Implementation plan

| Area | Change |
| --- | --- |
| FPS spawn | Spawn at the saved camera position instead of `Y = 100`. |
| Android camera | Handle native touch events and continuous look input. |
| Shared joystick | Shared touch mapping now lives in `voodoo-runtime`; native Android is wired first. Browser adapter and visible overlay remain. |
| Joystick appearance | Small, translucent grey controls; no bright arcade-style graphics. |
| Package ID | Prefix `voodoo.editor.` + validated suffix, defaulting to `mygame`. |
| App icon | Select a project image and generate Android launcher mipmap resources. |
| Build logs | Reduce the 280 px maximum height substantially. |

## Architecture notes

- Keep gameplay input state and touch-to-axis mapping in `voodoo-runtime`, not in Editor UI code.
- Use platform adapters to translate Android and browser touch events into the same runtime input representation.
- Keep the virtual joystick overlay subtle and readable over varied game scenes.
- Preserve mouse-look behavior on desktop while adding touch-look behavior on Android and Web.
- Keep Android package configuration in the source packaging flow; do not rely on manual edits to generated package folders.
- Validate the package suffix before invoking Gradle, and construct the final application ID as `voodoo.editor.<suffix>`.
- Generate standard Android launcher icon resources from the selected source image during packaging.

## Verification checklist

- [x] FPS controller starts from the saved camera position (with ground-level clamping) instead of an arbitrary high spawn point.
- [x] Native Android touch-look is routed through the shared touch input model.
- [ ] Shared virtual joystick movement and look controls work in Android Runtime.
- [ ] The same joystick behavior works in Web Runtime.
- [ ] Desktop mouse-look remains unchanged.
- [x] Package suffix validation rejects invalid Android application ID segments.
- [x] Gradle receives `voodoo.editor.<suffix>` as the Android Runtime application ID.
- [ ] Selected icon appears in the Android launcher at the generated density sizes.
- [x] Package build logs use a compact, scrollable 140 px area.
- [ ] Standalone Runtime builds remain free of Editor UI dependencies.

## Status

Implementation phase 1 is committed. It fixes the arbitrary FPS spawn height, adds shared touch movement/look mapping with a native touch adapter, validates the Android Runtime application ID suffix, and reduces the package log panel height.

Still pending: render the subtle grey joystick overlay, connect the same input model to Web Runtime, add Android launcher icon selection and mipmap generation, and verify the complete flow on physical Android and Web devices.
