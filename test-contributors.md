# Voodoo Rust — Platform Testing Contributors

Help us make Voodoo Rust reliable across operating systems, devices, and graphics backends!

Voodoo Rust is a multiplatform Rust game engine. Builds and CI checks are useful, but real testing on physical hardware is essential. We welcome developers who can build, launch, and exercise the editor or runtime on platforms we cannot regularly access.

## Current testing status

The project maintainer has personally tested the following targets:

| Platform / target | Status | What has been tested |
|---|---|---|
| Windows Editor | ✅ Tested | Editor build and launch |
| Windows Runtime | ✅ Tested | Native runtime build and execution |
| Web / HTML5 | ✅ Tested | Emscripten target build and browser execution |
| Linux Desktop | ⬜ Needs testing | Native build, editor launch, and runtime |
| macOS | ⬜ Needs testing | Native build, editor launch, and Metal runtime |
| Raspberry Pi 4 / 5 | ⬜ Needs testing | ARM64 build, launch, and Vulkan / GLES fallback |
| Raspberry Pi 3 / Zero 2 | ⬜ Needs testing | ARMv7 build and OpenGL ES runtime |
| Android | ⬜ Needs testing | APK build, launch, Vulkan, and touch input |
| iOS | ⬜ Needs testing | Device build, launch, and Metal |
| Android TV | ⬜ Needs testing | Native or WebGL2 build and remote navigation |
| Steam Deck / SteamOS | ⬜ Needs testing | Build, launch, and controller / Gamescope behavior |
| FreeBSD | ⬜ Needs testing | Native build and runtime |
| OpenBSD | ⬜ Needs testing | Native build and runtime |
| Haiku OS | ⬜ Needs testing | Native build and runtime |
+
| Web / HTML5 | ⬜ mobile browsers must work, needs testing android, ios , FF/chrome/opera 

A status of **Needs testing** means we still need a contributor to verify the target on a real system. It does not necessarily mean the target is unsupported.

## How to contribute

1. Check the build instructions in [How to Build the Engine](voodoo-rust/how-to-build-engine.md).
2. Build the relevant target and record whether compilation succeeds.
3. Launch the editor or runtime, as applicable.
4. Try a basic scene, rendering, input, and physics workflow where supported.
5. Report your results through a GitHub issue or pull request.

Please include:

- Operating system and version.
- Device / CPU architecture.
- GPU and graphics backend, if known.
- Rust and toolchain versions, if relevant.
- Whether the build succeeded.
- Whether the editor or runtime launched and worked.
- Logs, screenshots, and reproducible problems.

**Important:** A successful compile is not the same as a successful application test. Please report build and runtime results separately.

## Contributor recognition

**Every contributor who provides useful platform testing will be credited in the main Voodoo Rust README.**

We will list testers alongside the platform they helped verify. Testing one platform is already a valuable contribution, and repeated testing of new releases is welcome.

Thank you for helping bring Voodoo Rust to more developers and devices!

