//! Backend-independent runtime dependency boundary for Voodoo Rust.
//!
//! This crate intentionally does not depend on editor UI, windowing, packaging,
//! or graphics-backend implementation crates. Games can depend on this facade
//! to access the engine systems without pulling in the editor application.

// The Android application loop is compiled from the native binary module. Alias
// this library crate to its package name so that module's existing imports
// resolve exactly as they do when it is built as the desktop binary.
extern crate self as voodoo_runtime;

pub mod animation;
pub mod cinematic;
pub mod fracture;
pub mod fracture_debris;
pub mod networking;
pub mod orbit_camera;
pub mod project;
pub mod projectiles;
pub mod scripts;
pub mod softbody;
pub mod touch_input;
pub mod video;
#[cfg(feature = "fluid-simulation")]
pub mod fluid_runtime;
#[cfg(feature = "fluid-simulation")]
pub use fluid_runtime::{FluidRuntimeError, FluidRuntimeSystem};

#[cfg(feature = "fluid-simulation")]
pub use voodoo_fluid as fluid;

pub use voodoo_core as core;
pub use voodoo_gltf as gltf;
pub use voodoo_graph as graph;
pub use voodoo_net as net;
pub use voodoo_physics as physics;
pub use voodoo_render as render;
pub use voodoo_rhi as rhi;
pub use voodoo_ui as ui;

pub use fracture::{FractureFragments, FractureRuntimeError, FractureRuntimeSystem};
pub use fracture_debris::{FractureDebrisSettings, FractureDebrisSystem};
pub use networking::apply_replication_packets;
pub use scripts::{execute_main_script_frame, execute_sub_script_event, execute_sub_script_frame, reset_sub_script_runtime};

// The Android launcher symbol belongs only to the standalone Runtime APK.
// The Editor links this crate as a dependency and provides its own android_main.
#[cfg(all(target_os = "android", feature = "android-standalone"))]
#[path = "bin/native.rs"]
mod native_app;

#[cfg(all(target_os = "android", feature = "android-standalone"))]
pub use native_app::android_main;
