# Android TV Build & Testing

This document is the starting checklist for bringing the Voodoo Rust runtime to Android TV devices. It separates requirements to investigate from tests that have actually been completed. Do not mark a platform or device as supported until the relevant build and runtime checks have passed.

## Goals

- Build and package the Voodoo runtime for supported Android TV hardware.
- Make the application discoverable and launchable from the Android TV home screen.
- Support TV remotes and game controllers without requiring a touchscreen or mouse.
- Validate rendering, asset loading, Visual Script execution, networking, stability, and performance on real TV-class hardware.
- Keep Android TV-specific behavior isolated from desktop and ordinary Android builds where practical.

## Current status

- [ ] Android TV build configuration verified.
- [ ] Android TV manifest and launcher entry verified.
- [ ] APK installs and launches on a physical Android TV device.
- [ ] Remote-control navigation and Back behavior verified.
- [ ] Game controller input verified.
- [ ] Rendering and runtime feature tests completed.
- [ ] Performance and stability tests completed.

No device or build result is considered tested until its model, Android version, build revision, and test outcome are recorded below.

## Development prerequisites

Confirm and document the exact versions and paths used by the project before treating these as fixed requirements:

- Rust toolchain and installed Android Rust target(s).
- Android SDK, platform tools (adb), build tools, and NDK.
- Required native build tools and linker configuration for the Android target.
- Any project-specific environment variables and build features.
- A physical Android TV device or Android TV emulator image.

Record the actual versions used:

| Component | Tested version / path |
| --- | --- |
| Rust toolchain | TODO |
| Android SDK | TODO |
| Android NDK | TODO |
| Android platform / build tools | TODO |
| Host OS | TODO |
| Build command and features | TODO |

## Build and packaging checklist

- [ ] Identify the existing Android build path and determine whether it already supports TV devices.
- [ ] Confirm the required Android ABI(s), starting with the ABI supported by the target device (commonly arm64-v8a).
- [ ] Verify native libraries and all packaged assets are included in the APK.
- [ ] Verify application ID, version metadata, minimum/target SDK settings, and signing configuration.
- [ ] Inspect the merged Android manifest rather than relying only on source manifest files.
- [ ] Add the Android TV launcher intent/category and required TV metadata if needed.
- [ ] Declare touchscreen hardware as not required if the application can operate without it.
- [ ] Confirm the app appears in the TV launcher and can be started with the remote.
- [ ] Keep phone/tablet behavior valid if the same package is intended to support both form factors.

Do not assume that a successful generic Android APK build proves Android TV compatibility.

## Android TV application and input requirements

### Launcher and display

- [ ] Application is visible in the Android TV launcher.
- [ ] App starts directly into a usable TV-friendly screen.
- [ ] Layout is readable from typical viewing distance and respects TV safe areas.
- [ ] Fullscreen/immersive behavior is intentional and Back/system navigation remains usable.
- [ ] Orientation and display resizing are tested on target hardware.
- [ ] No required interaction depends on touch, hover, or a mouse cursor.

### Remote control

Test the actual remote key events delivered by each target device. Expected behavior should be defined explicitly:

- D-pad Up/Down/Left/Right: move focus or navigate the active runtime UI.
- Center/Enter: activate the focused item.
- Back: close the current screen or return to the previous safe state; it must not unexpectedly terminate gameplay or corrupt runtime state.
- Menu/Media keys: handle only when intentionally supported; otherwise ignore safely.
- Focus: always show a clear focused/selected state and never lose focus in a navigable UI.

A 3D game may use different remote mappings from menus. Document the mapping and provide a gamepad path for controls that a TV remote cannot reasonably express.

### Game controllers

- [ ] Detect supported Bluetooth and USB controllers.
- [ ] Verify buttons, D-pad, analog sticks, triggers, and connection/disconnection.
- [ ] Verify controller input does not conflict with Android system navigation.
- [ ] Document controller mappings and unsupported devices.

## Runtime validation

Run tests on both a minimal sample project and a representative real project where available.

- [ ] Application startup, shutdown, pause, and resume.
- [ ] Landscape/TV display rendering, viewport resizing, and fullscreen transitions.
- [ ] GPU renderer initialization and sustained 3D rendering.
- [ ] Texture, material, mesh, shader, and asset loading.
- [ ] Scene transitions and project loading.
- [ ] Visual Script VM execution and input events.
- [ ] Audio playback, volume behavior, and audio focus.
- [ ] Network connection, disconnect, reconnect, and multiplayer session behavior.
- [ ] Background/foreground transitions and device sleep/wake.
- [ ] Long-running stability and memory usage.
- [ ] Error reporting and useful runtime logs accessible through adb logcat.

Mark features unsupported or not yet tested explicitly; do not infer support from another platform.

## Test procedure

1. Record the source branch and exact commit SHA.
2. Record the build command, enabled Cargo features, target ABI, SDK/NDK versions, and build result.
3. Install the APK on the target device using the project's documented install procedure (or adb install).
4. Launch from the Android TV home screen, not only through a development command.
5. Exercise the remote, game controller, lifecycle, rendering, assets, VM, audio, and networking checklists above.
6. Capture relevant logs and record reproducible failures with steps to reproduce.
7. Repeat after fixes and record the new commit SHA.

Useful device diagnostics:

```sh
adb devices
adb shell getprop ro.build.version.release
adb shell getprop ro.build.version.sdk
adb shell getprop ro.product.model
adb shell getprop ro.product.cpu.abi
adb logcat
```

These commands collect basic device information and logs; they are not a substitute for the project's actual build instructions.

## Test results

Add one entry per tested device/build. Keep failed and partial results; they help prevent regressions.

| Date | Device / emulator | Android version | ABI | Commit | Result / notes |
| --- | --- | --- | --- | --- | --- |
| TODO | Not tested yet | — | — | — | Initial test pending |

Suggested result values: **Pass**, **Fail**, **Partial**, or **Not tested**.

## Known issues and follow-up work

- [ ] Determine the canonical Android build command and document it here after verifying it locally.
- [ ] Confirm whether a dedicated Android TV manifest/flavor is needed or whether the existing Android package can safely serve both phone and TV.
- [ ] Implement and test TV-friendly focus navigation for any runtime/editor-facing UI intended to run on TV.
- [ ] Define default remote and game-controller mappings.
- [ ] Establish a repeatable APK packaging and installation workflow.
- [ ] Add Android TV build/test coverage to the platform support documentation once results exist.

## Support policy

Android TV support is **experimental / unverified** until a real device has passed the build, launcher, input, runtime, and stability checks. Emulator results are useful but must be labeled as emulator tests and must not be presented as physical-device validation.
