# Voodoo Rust Android Runtime

This is a separate Android application for the standalone game Runtime. It does not use the Editor launcher, Editor crate, or Editor UI.

## Build from the Editor

Use **Packages → Build Android Runtime APK…** in the Voodoo Editor. The action captures the currently open project, copies all registered project assets into the APK staging directory, builds the ARM64 Runtime native library with `android-standalone`, runs Gradle, and copies the finished APK to `packages/android-runtime-build/voodoo-runtime-debug.apk` by default.

This is separate from **Build Android Editor…**. The Editor APK continues to use `voodoo_editor`; the standalone game APK uses `voodoo_runtime` and application ID `com.voodoo.rust.runtime`.

## Build the native Runtime library

From the `voodoo-rust` workspace root:

```powershell
cargo ndk -t arm64-v8a -o ./packages/android-runtime/jniLibs build -p voodoo-runtime --lib --release --features android-standalone
```

The `android-standalone` feature enables the Runtime's exported `android_main` symbol. It is deliberately opt-in: when the Editor links `voodoo-runtime` as a dependency, that symbol stays disabled so it cannot collide with the Editor's own Android launcher.

The Android library target exports `android_main` from `libvoodoo_runtime.so`. The existing Editor app continues to use its separate `voodoo_editor` library and package.

## Package a game project

Copy the standalone Runtime package into:

```
packages/android-runtime/app/src/main/assets/voodoo-runtime/
  projects/voodoo-runtime-project.json
  assets/...
```

Keep asset paths relative to the Runtime package's `assets/` directory. Do not place large geometry payloads inline in the project JSON.

The launcher copies this directory to the app-private `files/voodoo-runtime/` directory before the Rust Runtime starts. The Runtime reads the project and assets from that directory.

The Editor build action recreates this staging directory from the currently open project on each build, including its registered assets. The checked-in `README.txt` is only a placeholder for manual Gradle builds.

## Build the APK

From the repository root, with the Android SDK and Gradle available:

```powershell
gradle -p ./voodoo-rust/packages/android-runtime :app:assembleDebug
```

APK output:

```
voodoo-rust/packages/android-runtime/app/build/outputs/apk/debug/app-debug.apk
```

The Runtime application ID is `com.voodoo.rust.runtime`; the Editor remains `com.voodoo.rust.editor`. Both can be installed side by side.

## Current scope

- Separate GameActivity launcher and native library.
- Shared standalone Runtime renderer, scene, physics, and visual-script VM.
- Project/assets staged into app-private storage.
- No Editor crate or Editor UI dependency.
- Android touch/gameplay input and device validation remain to be tested.
