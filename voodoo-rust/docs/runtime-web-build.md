# Standalone Web Runtime and Web Editor

The Emscripten targets are intentionally separate:

| Target | Cargo command | Cargo target directory | Staged output |
|---|---|---|---|
| Game runtime | voodoo-runtime / voodoo-runtime-web | target/web-runtime | packages/web |
| Web editor | voodoo-editor / voodoo-editor-app | target/web-editor | packages/web-editor |

Each target has its own Cargo configuration and Emscripten shell:

- .cargo/config-web-runtime.toml → web/shell-runtime.html
- .cargo/config-web-editor.toml → web/shell-editor.html

Run web/build-runtime.ps1 or web/build-runtime.sh for the game runtime.
Run web/build-editor.ps1 or web/build-editor.sh for the editor.

The Windows PowerShell scripts initialize EMSDK automatically. They prefer
Emscripten 6.x native launchers (emcc.exe / em++.exe / emar.exe), then fall
back to legacy .bat or extensionless launchers. They also set the compiler
environment used by Cargo build scripts such as meshopt. The scripts read
EMSDK and Jolt paths from voodoo.package.config.json when explicit parameters
or environment variables are not supplied.

## Browser physics backend

The Web Runtime defaults to the deterministic fallback. To use full Jolt physics
in the browser, enter a valid Jolt source root in Editor → Package Configuration
→ Jolt Physics. The Editor's Web Runtime package button builds the Emscripten
Jolt archive from that saved path before building the runtime.

The standalone PowerShell script reads the same saved `jolt_physics_path`
from `voodoo.package.config.json`, or accepts an explicit `-JoltPath`:

```powershell
$env:VOODOO_WEB_JOLT = "1"
.\\web\\build-runtime.ps1 -EmsdkPath "G:\\emsdk" -JoltPath "F:\\JoltPhysics"
```

When `VOODOO_WEB_JOLT=1`, the script validates the Jolt source root and
automatically builds `Build/WASM_Distribution/**/libJolt.a` if it is missing.
It enables `voodoo-physics/jolt-cpp` only for the Web Runtime target, so a
native Windows Jolt library is never selected for a browser build.

Unset `VOODOO_WEB_JOLT` to build the fallback variant again. The browser
console reports the backend and its actual capabilities at startup.

Both builds preload the repository's assets/ directory into their own generated
Emscripten data package. The build scripts stage the JavaScript, WebAssembly,
data package, and matching shell into separate output directories.

The game runtime compiles the project's Visual Script graph and dispatches its
`OnStart` event once, followed by `OnTick` each frame. Runtime-created procedural
meshes and GLB/OBJ/PLY assets are added to the rendered scene. In first-person
camera mode, use mouse movement to look and WASD/arrows plus Space/Shift to move
and jump/sprint. In free-fly mode, drag with a mouse button to look, use the
wheel to move forward or backward, and use WASD/arrows plus Q/E to fly.

## Runtime dependency boundary

The voodoo-runtime library remains backend-independent. It exposes engine
systems and does not depend on voodoo-editor, egui, winit, or a graphics
backend implementation. The standalone Emscripten binary adds only the
Emscripten RHI backend as a target-specific dependency.

The standalone Web entry point creates a runtime scene and drives the renderer
without constructing the editor application. The runtime has a lightweight
visual-script host for scene transforms and runtime mesh/asset creation; editor
UI and physics operations remain editor-owned.
