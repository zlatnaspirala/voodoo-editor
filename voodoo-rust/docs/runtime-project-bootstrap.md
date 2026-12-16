# Runtime Project Bootstrap

## Goal

The standalone Web Runtime must load and execute the project currently open in the
editor when the user selects **Package → Web**. The existing browser editor remains
a separate product and build target.

## Web target contract

- **Web Editor** builds the full editor application and keeps its authoring UI.
- **Web Runtime** builds the standalone player and must not depend on editor UI,
  editor windowing, or editor packaging code.
- Packaging a Web Runtime build stages the current project's serialized document
  and every referenced runtime asset. It must not silently substitute an empty
  scene or a hard-coded sample scene.

## Project compatibility contract

The shared project document must preserve the existing `.voodoo.json` format.
The first extraction must account for all persisted data, not only entities:

- entity transforms, primitive types, hierarchy, physics, lights and probes;
- mesh geometry, LOD data, meshlets, mesh slots and material assignments;
- material and asset-path references;
- render settings and camera state, including cinematic camera data;
- the main Visual Script graph, entity sub-scripts and script variables;
- shader graph data and game UI canvas data.

Existing optional fields and serde defaults are compatibility behavior. Do not
rename fields, change enum encodings, or bump the project version as part of
a mechanical extraction.

The project format must not depend on editor-only modules. The existing
`voodoo-runtime` crate is the shared boundary for this work; do not introduce a
separate `voodoo-project` crate unless a concrete independent consumer later
justifies it. Put the serializable document types and JSON encode/decode API in
`voodoo_runtime::project`. Keep editor workflow state (`ProjectState`, project
scanning, dirty state and filesystem dialogs) in `voodoo-editor`.

Move cinematic camera data out of the editor-only input module into a shared
runtime-usable location, and use the existing `voodoo_ui::UiCanvas` type directly.
The editor may re-export shared project types to minimize churn in existing
editor code.

## Implementation sequence

1. Extract the serializable project document and its JSON encode/decode API into
   `voodoo-runtime::project`; keep `ProjectState` in the editor.
2. Move scene reconstruction behind the runtime API. Keep reconstruction
   behavior and project compatibility identical to the editor.
3. Initialize the runtime Visual Script VM, compile the saved main graph and
   dispatch its startup event. Preserve sub-script/controller behavior needed by
   the project.
4. Make Web packaging stage the currently open project's JSON and all referenced
   assets. Unsaved projects must be handled explicitly rather than packaging a
   stale on-disk copy.
5. Load the staged project in the standalone browser runtime instead of creating
   an empty `Scene::new()` as the final startup scene.

## Regression test matrix

- Deserialize representative legacy `.voodoo.json` files without migration.
- Round-trip a project containing entities, mesh geometry, material slots,
  physics, hierarchy, shader graph, Visual Script graph, sub-scripts, variables,
  cinematic camera data and UI canvas.
- Compare editor and runtime scene reconstruction for the same project fixture.
- Verify the runtime compiles the saved Visual Script and dispatches startup once.
- Verify referenced assets are copied with stable relative paths and missing assets
  produce actionable packaging errors.
- Verify Web packaging uses the currently open project, including unsaved changes.
- Build both Web targets: the full browser editor remains available, and the
  standalone runtime loads the packaged project without editor dependencies.

## Current known gap

The standalone runtime entry point currently creates `Scene::new()` and renders
it. It does not yet deserialize a project, reconstruct its scene, initialize the
project's Visual Script graph, or stage project assets. A successful empty frame
loop is therefore not evidence that project startup works.