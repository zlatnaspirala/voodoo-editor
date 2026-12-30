# Android Runtime Input and Packaging Plan

## Goal

Bring the standalone Android Runtime closer to desktop gameplay while preserving the shared Runtime architecture. Keep platform-specific input adapters thin, and avoid adding Editor dependencies to packaged games.

## Implementation plan

| Area | Change |
| --- | --- |
| FPS spawn | Spawn at the saved camera position instead of `Y = 100`. |
| Android camera | Handle native touch events and continuous look input. |
| Shared joystick | Put movement/look state and touch mapping in `voodoo-runtime`; feed it from both platform adapters. |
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

- [ ] FPS controller starts at the saved camera position and does not fall from an arbitrary high spawn point.
- [ ] Android touch-look remains responsive after startup and while the player is moving.
- [ ] Shared virtual joystick movement and look controls work in Android Runtime.
- [ ] The same joystick behavior works in Web Runtime.
- [ ] Desktop mouse-look remains unchanged.
- [ ] Package suffix validation rejects invalid Android application ID segments.
- [ ] APK application ID matches `voodoo.editor.<suffix>`.
- [ ] Selected icon appears in the Android launcher at the generated density sizes.
- [ ] Package build logs remain readable in a compact, scrollable area.
- [ ] Standalone Runtime builds remain free of Editor UI dependencies.

## Status

Planning document only. No implementation changes are included in this file.
