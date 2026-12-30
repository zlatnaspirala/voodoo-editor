# Voodoo Rust Android TV Runtime

This is a dedicated Android TV application wrapper for the standalone Rust Runtime.
It deliberately does not reuse the phone/tablet Android manifest or application ID.

## Platform rules

- Android TV application ID: `com.voodoo.rust.androidtv`.
- Leanback launcher entry: `MAIN + LEANBACK_LAUNCHER`.
- Declares `android.hardware.touchscreen` as not required.
- Requires the Android TV Leanback feature.
- Provides a TV launcher banner and landscape activity.
- Loads the shared `libvoodoo_runtime.so` native runtime.
- Stages the exact packaged project and assets from APK assets into app-private storage.

The runtime engine and project content format remain shared. TV-specific launcher,
manifest and packaging configuration stay isolated in this project.

## Build

The Editor package action should build the native runtime libraries into
`jniLibs/<abi>/`, stage the open project under
`app/src/main/assets/voodoo-runtime/`, then run:

```powershell
.gradlew.bat :app:assembleDebug
```

The generated APK is copied to the selected package output directory as
`voodoo-android-tv-debug.apk`.

Do not treat an APK build as proof of full Android TV support. Validate launcher
visibility, remote input, controller input, lifecycle, rendering and performance
on a real TV device. See `android-tv-testing.md` for the test checklist.
