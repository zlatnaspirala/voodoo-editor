//! Optional fluid simulation component definitions.
//! This crate has no editor, windowing, renderer-backend or Jolt dependency.

mod settings;

pub use settings::{FluidBackend, FluidQuality, FluidSettings, FluidSettingsError, FluidSolverKind};
