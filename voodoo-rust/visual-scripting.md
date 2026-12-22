# Visual Scripting

**Build gameplay logic with nodes instead of writing every behavior by hand.**

Voodoo Rust includes a visual scripting editor backed by a Rust runtime virtual
machine (VM). Create a graph, connect execution and data pins, set node values,
and compile the graph into a program that the engine VM executes.

## Visual Script vs. Shader Graph

These are two different tools:

- **Visual Script** controls gameplay and scene behavior: events, variables,
  transforms, math, logic, physics, controllers, rendering, networking, and UI.
- **Shader Graph** is for authoring material/shader logic. It does not replace
  the gameplay VM.

## How a script runs

1. Add an event node to choose when the behavior starts.
2. Add action and data nodes from the node picker.
3. Connect execution pins to define the order of actions.
4. Connect data pins to provide values such as numbers, vectors, strings, or
   selected assets.
5. Press **Play** to run the compiled graph in the VM.

The editor includes node categories for Events, Scene & Assets, Transform,
Math & Vector, Conversions, Variables, Logic & Flow, Vertex Animation &
Physics, Render & Net, Controllers, Game UI, and Comments.

## Events

Common event entry points include:

- **On Tick** — run behavior during the update loop.
- **On Collision** — respond to collision events.
- **On Net Event** — respond to a network event delivered to the script VM.

Time and Delta Time nodes are available for time-based behavior.

## Variables and reusable object behavior

Project-level variables can be Number, Boolean, String, or Object values.
Object variables store JSON-compatible structured data; they are not scene
entity references.

Use per-entity Sub-Scripts when behavior belongs to a particular scene object.
The Sub-Scene & Script Studio supports object-specific hierarchies and scripts,
including load, tick, and collision behavior. This keeps an object's logic
together instead of placing every behavior in one large global graph.

## Scene and asset nodes

Visual Script can work with scene objects and assets. Examples include:

- Creating mesh and GLB objects.
- Loading PLY point clouds and 3D Gaussian Splat assets.
- Adjusting splat scale.
- Reading scene and transform information.
- Using math, vector, conversion, branching, and variable nodes.

Asset pins can use editor asset pickers, so users can select project assets
instead of manually typing paths.

## Runtime

Visual scripts are compiled and executed by the engine's VM, not by the editor
canvas itself. The shared runtime can load project data and execute scripts
without depending on the Editor UI.

For a practical starting point, explore the
[`06_visual_script_multiplayer.rs` example](examples/06_visual_script_multiplayer.rs)
and the [examples guide](examples/README.md).

---

Related: [Dedicated Server](dedicated-server.md) ·
[How to Build the Engine](how-to-build-engine.md)
