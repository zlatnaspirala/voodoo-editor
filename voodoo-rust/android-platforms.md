# Android Editor Experiment and Runtime Plan

## Preserve the Android Editor experiment

The current Android application is the experimental **Voodoo Editor** build. Keep it available as a separate target; do not replace it with the game runtime or remove its Android entry point.

### Recorded milestone — 2026-12-29

- The full Editor application was reported running with graphics on a physical Android device.
- The active graphics backend (Vulkan or WebGL/GLES) has not yet been identified.
- Performance is currently poor and is not the immediate goal.
- Some runtime behavior is still missing or needs investigation.
- This is an experimental milestone, not a production-ready Android Editor release.

The Editor Android launcher currently loads the `voodoo_editor` native library. Preserve that identity and build path while the separate Runtime target is developed.

## Android Runtime — separate application

The next Android deliverable is a classic standalone game Runtime, equivalent in responsibility to the existing Web Runtime. It must not link or initialize Editor UI.

### Runtime responsibilities

- Load the packaged Voodoo project and its referenced assets.
- Initialize the shared scene, renderer, physics, visual-script VM, animation, input, and networking systems.
- Render the game scene and process gameplay input.
- Contain no editor panels, hierarchy, inspector, asset browser, node graph editor, editor menus, or editor-only dependencies.

Keep the runtime engine crates shared. Platform launchers and packaging are target-specific; do not fork the renderer or project format for Android.

### Confirmed implementation blockers in the current `dev` branch

1. **No Android Runtime entry point.** `crates/voodoo-runtime/src/bin/native.rs` ends in a desktop `EventLoop::new()` / `run_app()` main function. Unlike `voodoo-editor`, it does not expose an Android `android_main(AndroidApp)` entry point using winit's Android event-loop extension.
2. **Missing Android target dependencies for Runtime.** `crates/voodoo-runtime/Cargo.toml` enables winit for non-Emscripten targets, but does not enable winit's `android-game-activity` feature or add the Android activity dependency used by the Editor launcher.
3. **Runtime package root is desktop-oriented.** The native Runtime resolves its data directory from `std::env::current_exe()` and reads `projects/voodoo-runtime-project.json` plus an adjacent `assets/` directory. Android APKs do not provide this desktop executable-adjacent directory layout. Android packaging must bundle the project/assets and make them available through Android app storage or an Android asset-loading layer.
4. **Current Android launcher is Editor-specific.** `packages/android/app/src/main/AndroidManifest.xml` names the native library `voodoo_editor`. The Runtime needs a distinct launcher/library identity so the experimental Editor build remains installable and testable.

### Recommended implementation sequence

1. Preserve the existing Editor Android target unchanged.
2. Extract/reuse the standalone Runtime application loop behind a shared Runtime application module, so desktop and Android use the same game loop and systems.
3. Add an Android Runtime library entry point using `android_main` and winit's `android-game-activity` integration. Keep Editor crates out of this dependency graph.
4. Add a separate Android Runtime Gradle/application target and native library name; do not overwrite the Editor APK target.
5. Define Android project packaging: include `voodoo-runtime-project.json` and referenced assets, then expose them through a safe app-private runtime data root. Preserve asset-relative references and avoid embedding large geometry into project JSON.
6. Build and test the Runtime APK independently. Verify project loading, texture/mesh assets, input, VM execution, rendering, and logs on device.
7. Identify and record the actual graphics backend on the device (Vulkan vs GLES/WebGL path) before optimizing performance.

### Acceptance criteria

- Editor APK still launches the experimental full Editor.
- Runtime APK launches directly into the game scene with no Editor UI or Editor crate dependencies.
- Runtime loads its packaged project and all referenced assets without relying on `current_exe()` directory layout.
- Both targets can be built and installed independently.
- Android Runtime does not modify or vendor the external Jolt Physics source tree.
