//! Optional GPU fluid simulation primitives.
//! This crate has no editor, windowing, renderer-backend or Jolt dependency.

mod demo;
mod gpu;
mod settings;

pub use demo::{FluidDemoError, FluidParticleBlock};
pub use gpu::{FluidGpuError, FluidGpuLimits, FluidGpuSolver};
pub use settings::{FluidBackend, FluidQuality, FluidSettings, FluidSettingsError, FluidSolverKind};
