# Android Editor Experiment and Runtime Plan

## Preserve the Android Editor experiment

The current Android application is the experimental **Voodoo Editor** build. Keep it available as a separate target; do not replace it with the game runtime or remove its Android entry point.

### Recorded milestone — 2026-12-29

- The full Editor application was reported running with graphics on a physical Android device.
- The active graphics backend (Vulkan or WebGL/GLES) has not yet been identified.
- Performance is currently poor and is not the immediate goal.
- Some runtime behavior is still missing or needs investigation.
- This is an experimental milestone, not a production-ready Android Editor release.

The Editor Android launcher loads the `voodoo_editor` native library. Preserve that identity and build path while the separate Runtime target is developed.

## Android Runtime — separate application

The next Android deliverable is a classic standalone game Runtime, equivalent in responsibility to the existing Web Runtime. It must not link or initialize Editor UI.

### Runtime responsibilities

- Load the packaged Voodoo project and its referenced assets.
- Initialize the shared scene, renderer, physics, visual-script VM, animation, input, and networking systems.
- Render the game scene and process gameplay input.
- Contain no editor panels, hierarchy, inspector, asset browser, node graph editor, editor menus, or editor-only dependencies.

Keep the runtime engine crates shared. Platform launchers and packaging are target-specific; do not fork the renderer or project format for Android.

### Android Runtime implementation status — 2026-12-29

The first separate Runtime launcher slice is committed on `dev`. The native Runtime library build passed locally, but the Editor Android build exposed an entry-point collision; the launcher is now feature-gated to keep the two apps independent.

### Implemented

- `voodoo-runtime` can be built as an Android shared library (`cdylib`) as well as an ordinary Rust library.
- The standalone Runtime exports `android_main` only when the opt-in `android-standalone` feature is enabled.
- The Editor links `voodoo-runtime` without that feature and retains its own `android_main` entry point.
- Android Runtime uses `android-activity` / `android_logger`; the desktop `main` remains the entry point for Windows/Linux/macOS.
- The native Runtime resolves its Android data root from Android app-private storage rather than relying on the desktop executable directory.
- A separate Gradle application exists under `packages/android-runtime/`, with application ID `com.voodoo.rust.runtime` and native library name `voodoo_runtime`.
- The existing Editor package remains under `packages/android/`, with application ID `com.voodoo.rust.editor` and native library name `voodoo_editor`.
- The Runtime launcher stages the packaged `voodoo-runtime/` asset directory into app-private storage before the Rust Runtime starts.

### Build and package

The Editor now exposes a separate **Packages → Build Android Runtime APK…** action. It captures the currently open project, stages the project's registered assets into the Runtime APK, builds the Runtime shared library with the standalone launcher feature, and invokes the separate Gradle project under `packages/android-runtime/`.

The output is written to `packages/android-runtime-build/voodoo-runtime-debug.apk` by default. The Editor Android action remains separate and continues to build the Editor APK.

The equivalent native-library command, when building manually from the `voodoo-rust` workspace root, is:

```powershell
cargo ndk -t arm64-v8a -o ./packages/android-runtime/jniLibs build -p voodoo-runtime --lib --release --features android-standalone
```

Do not enable `android-standalone` when building the Editor. The Editor build must continue to link its own Android launcher without a second exported `android_main` symbol.

The build action stages content under:

```
packages/android-runtime/app/src/main/assets/voodoo-runtime/
  projects/voodoo-runtime-project.json
  assets/...
```

It then builds the APK through the separate Runtime Gradle project. See `packages/android-runtime/README.md` for details.

### Not yet verified / remaining work

- The standalone native Android Runtime library build has passed; Gradle packaging and device launch have not yet been verified.
- The checked-in asset folder contains only a staging README; an exported project and every referenced asset must be copied here before the game scene can load.
- Verify Gradle packaging, install/launch, project loading, rendering, and logs on a physical device.
- Validate touch/gameplay input. The native Runtime currently handles desktop keyboard/mouse events; Android touch controls need an explicit pass.
- Validate physics backend behavior on Android. This initial path does not enable the optional C++ Jolt backend.
- Identify the actual graphics backend (Vulkan vs GLES) on device before performance work.

### Acceptance criteria

- Editor APK still launches the experimental full Editor.
- Runtime APK launches directly into the game scene with no Editor UI or Editor crate dependency.
- Runtime loads its packaged project and all referenced assets from app-private storage.
- Both targets can be built and installed independently.
- Android Runtime input, VM execution, rendering, and logs are verified on device.
- Android Runtime does not modify or vendor the external Jolt Physics source tree.
