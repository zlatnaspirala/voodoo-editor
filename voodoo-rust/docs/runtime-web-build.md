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
The Emscripten SDK must be activated before running either script.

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
