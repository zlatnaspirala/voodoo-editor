
My proposed implementation order
1

Browser input — first priority

Fix the shared Emscripten input bridge. Check callback registration results instead of silently ignoring them. Make canvas/document event targeting reliable, handle pointer capture and focus, and keep editor UI events separate from camera controls.
- Editor: click, select, drag, gizmos, scroll, keyboard.
- Runtime: mouse-look/orbit, wheel zoom, keyboard movement.
- No gizmos or editor dependencies in runtime.
2

Visual Script startup VM

The packaged project already contains script_graph and script_variables, but the standalone runtime currently doesn't execute them. We need to initialize the VM, compile the saved graph, and dispatch the startup event.

This should bring back your dynamically created ground, sphere and cube.
3

Real material and texture restoration

I found a concrete gap: the runtime currently creates materials from basic color, metallic and roughness values, but doesn't restore the saved texture set or resolve material_asset paths.

We'll implement asset resolution and texture upload, keeping the editor and runtime material definitions compatible.
4

Graphics quality and resolution
- Verify why FXAA isn't visibly working.
- Check WebGPU versus WebGL2 capability selection.
- Improve browser pixel-ratio and canvas resolution handling.
- Restore texture filtering and mipmaps.
- Tune shadows, reflections and post-processing without making the frame loop unnecessarily expensive.
One important graphics decision
I don't want to force MSAA everywhere. The best solution is capability-based:
- Use MSAA when the selected backend and render pipeline support it.
- Otherwise use FXAA or another appropriate post-process fallback.
- Avoid rendering at unnecessarily high resolution on weaker devices.
