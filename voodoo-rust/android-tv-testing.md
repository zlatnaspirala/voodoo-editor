# Android TV Build & Testing

This checklist covers the standalone Voodoo Rust Android TV Runtime. Android TV is a
separate packaging target from the classic Android Runtime APK: the engine and
project format are shared, while the application wrapper, package identity,
manifest, launcher metadata and packaging output are independent.

## Packaging architecture

- Android Runtime Gradle project: `packages/android-runtime`.
- Android TV Runtime Gradle project: `packages/android-tv-runtime`.
- Android TV application ID: `com.voodoo.rust.androidtv`.
- Android TV output APK: `packages/android-tv/voodoo-android-tv-debug.apk` (default).
- Android TV native library: `libvoodoo_runtime.so`; it does not package the Editor library.
- TV content is staged under `app/src/main/assets/voodoo-runtime/` from the open Editor project.
- TV wrapper declares Leanback launcher support and touchscreen as not required.
- TV wrapper has its own banner, landscape launcher activity and AppCompat theme.

The Editor's Android TV Package action builds the standalone Runtime native library,
stages the open project and registered assets, invokes the dedicated TV Gradle
project, and copies the resulting APK to the selected output folder. The normal
Android Runtime project and output are not used or modified by this path.

## Current implementation status

- [x] Dedicated Android TV Gradle application project created.
- [x] Dedicated Android TV application ID and launcher Activity created.
- [x] Leanback launcher intent and TV feature declaration added.
- [x] Touchscreen declared optional.
- [x] TV launcher banner resource added.
- [x] Android TV package action routed through the standalone Runtime build.
- [x] TV APK has a separate output name and ADB install/launch path.
- [ ] Build the APK locally from the Editor on a configured Android SDK/NDK host.
- [ ] Install and launch from a physical Android TV launcher.
- [ ] Verify remote D-pad, Select and Back behavior.
- [ ] Verify game controller input.
- [ ] Validate rendering, assets, VM, networking, lifecycle and stability on TV hardware.

A checked implementation item means source/configuration exists; it does not mean a
successful APK build or device test has been completed.

## Build prerequisites

- Rust toolchain with the Android target for `arm64-v8a`.
- `cargo-ndk`.
- Android SDK platform/build-tools 36 and platform-tools.
- Android NDK supported by the project.
- JDK 17+ and the Gradle wrapper distributed with `packages/android`.
- Physical Android TV device or Android TV emulator for validation.

## Device test checklist

### Launcher and display

- [ ] APK installs successfully.
- [ ] App appears in the Android TV launcher.
- [ ] Launcher displays the Voodoo TV banner and app name.
- [ ] App starts directly into the packaged project.
- [ ] Landscape rendering and viewport sizing work.
- [ ] Safe areas and readable UI scale are acceptable from viewing distance.

### Remote and controller

- [ ] D-pad Up/Down/Left/Right reaches intended runtime navigation.
- [ ] Center/Enter activates the focused item.
- [ ] Back returns to a safe prior state without corrupting gameplay.
- [ ] Focus remains visible and does not become trapped or disappear.
- [ ] Bluetooth/USB gamepad buttons, D-pad, sticks and triggers work.
- [ ] Controller connect/disconnect is handled safely.

A successful APK build does not prove remote-control compatibility. Record actual
key events and behavior from each target device. A 3D game may use a different
remote mapping from menu navigation.

### Runtime validation

- [ ] Startup, pause, resume and shutdown.
- [ ] Vulkan initialization and fallback behavior on supported hardware.
- [ ] GLES compatibility where the device does not provide the preferred Vulkan path.
- [ ] Mesh, texture, material, shader and asset loading.
- [ ] Project identity and packaged project contents.
- [ ] Visual Script VM execution and input events.
- [ ] Audio playback and audio focus.
- [ ] Networking and reconnect behavior.
- [ ] Device sleep/wake and long-running stability.
- [ ] Useful diagnostics through `adb logcat`.

## Useful device diagnostics

```sh
adb devices
adb shell getprop ro.build.version.release
adb shell getprop ro.build.version.sdk
adb shell getprop ro.product.model
adb shell getprop ro.product.cpu.abi
adb logcat
```

## Test results

Record the source branch and exact commit SHA with every result.

| Date | Device / emulator | Android version | ABI | Commit | Result / notes |
| --- | --- | --- | --- | --- | --- |
| TODO | Not tested yet | — | — | — | APK/device test pending |

## Support policy

Android TV remains **experimental / unverified** until a physical TV device passes
the build, launcher, remote, controller, runtime and stability checks. Emulator
results are useful but must be labeled as emulator tests.
