# Voodoo Rust Android application

This directory contains the Android application wrapper for the native Rust editor.

## Architecture

- `app/src/main/java/.../MainActivity.java` is the Android launcher. It extends
  AndroidX GameActivity and loads `libvoodoo_editor.so`.
- `android-activity` / winit dispatches Android lifecycle and input events to
  the Rust `android_main` entry point in `voodoo-editor`.
- Native libraries are produced by the Editor's Android package action with
  `cargo-ndk` and placed in `jniLibs/<abi>/`.
- Gradle packages the available ABIs without hard-coding an ABI filter.

The launcher uses AndroidX GameActivity 4.4.2, matching the GameActivity-based
winit Android backend. Do not enable GameActivity Prefab or add its native C++
glue: `android-activity` supplies the Rust-compatible native glue.

## Build a debug APK

1. Install Android SDK Platform 36 and Android SDK Build-Tools.
2. Install JDK 17 or newer.
3. Open this directory in Android Studio and allow Gradle sync, or run the checked-in Gradle wrapper:

   ```powershell
   .\\gradlew.bat assembleDebug
   ```

4. Install the generated APK:

   ```powershell
   adb install -r app/build/outputs/apk/debug/app-debug.apk
   ```

Gradle reads native libraries directly from `jniLibs/<abi>/`. The native build must have populated `jniLibs/arm64-v8a/libvoodoo_editor.so`
before building the APK. The Editor's **Build Android** action now performs both
stages and copies the resulting APK to `packages/android/voodoo-debug.apk`.

## Package identity

The default application ID is `com.voodoo.rust.editor`. Change
`VOODOO_APPLICATION_ID` in `gradle.properties` before distributing the app
or uploading it to Google Play. The Play application ID must be unique and
must remain stable after the first release.

## Native library name

Keep all three names aligned:

- Cargo library: `voodoo_editor`
- Android `System.loadLibrary`: `voodoo_editor`
- Manifest `android.app.lib_name`: `voodoo_editor`

Android resolves that name to `libvoodoo_editor.so`.
