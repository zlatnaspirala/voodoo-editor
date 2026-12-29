use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FluidSolverKind {
    #[default]
    Sph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FluidBackend {
    #[default]
    Automatic,
    GpuCompute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FluidQuality {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl FluidQuality {
    pub const fn recommended_particle_budget(self) -> u32 {
        match self {
            Self::Low => 2_048,
            Self::Medium => 8_192,
            Self::High => 32_768,
            Self::Ultra => 65_536,
        }
    }
    pub const fn recommended_substeps(self) -> u32 {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
            Self::Ultra => 4,
        }
    }
}

/// Small authored defaults only. Particle arrays, grids, GPU buffers and
/// simulation caches are transient and must never be stored in project JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FluidSettings {
    pub enabled: bool,
    pub solver: FluidSolverKind,
    pub backend: FluidBackend,
    pub quality: FluidQuality,
    pub particle_count: u32,
    pub max_particles: u32,
    pub smoothing_radius: f32,
    pub particle_radius: f32,
    pub rest_density: f32,
    pub pressure_stiffness: f32,
    pub viscosity: f32,
    pub particle_mass: f32,
    pub gravity: [f32; 3],
    pub fixed_time_step: f32,
    pub max_substeps: u32,
    pub bounds: [f32; 3],
    pub adaptive_quality: bool,
    pub target_simulation_ms: f32,
}

impl Default for FluidSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            solver: FluidSolverKind::Sph,
            backend: FluidBackend::Automatic,
            quality: FluidQuality::Medium,
            particle_count: 4_096,
            max_particles: 8_192,
            smoothing_radius: 0.5,
            particle_radius: 0.05,
            rest_density: 1_000.0,
            pressure_stiffness: 3.0,
            viscosity: 0.08,
            particle_mass: 0.02,
            gravity: [0.0, -9.81, 0.0],
            fixed_time_step: 1.0 / 60.0,
            max_substeps: 2,
            bounds: [8.0, 8.0, 8.0],
            adaptive_quality: true,
            target_simulation_ms: 2.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FluidSettingsError {
    ZeroParticleCapacity,
    ParticleCountExceedsCapacity,
    ParticleCapacityTooLarge,
    InvalidSmoothingRadius,
    InvalidParticleRadius,
    InvalidDensity,
    InvalidTimeStep,
    InvalidBounds,
    InvalidPhysicalParameter,
    InvalidGravity,
    InvalidPerformanceTarget,
}

impl FluidSettings {
    pub fn validate(&self) -> Result<(), FluidSettingsError> {
        if self.max_particles == 0 { return Err(FluidSettingsError::ZeroParticleCapacity); }
        if self.particle_count > self.max_particles { return Err(FluidSettingsError::ParticleCountExceedsCapacity); }
        if self.max_particles > 262_144 { return Err(FluidSettingsError::ParticleCapacityTooLarge); }
        if !self.smoothing_radius.is_finite() || self.smoothing_radius <= 0.0 {
            return Err(FluidSettingsError::InvalidSmoothingRadius);
        }
        if !self.particle_radius.is_finite() || self.particle_radius <= 0.0 || self.particle_radius > self.smoothing_radius {
            return Err(FluidSettingsError::InvalidParticleRadius);
        }
        if !self.rest_density.is_finite() || self.rest_density <= 0.0 {
            return Err(FluidSettingsError::InvalidDensity);
        }
        if !self.pressure_stiffness.is_finite() || self.pressure_stiffness < 0.0
            || !self.viscosity.is_finite() || self.viscosity < 0.0
            || !self.particle_mass.is_finite() || self.particle_mass <= 0.0 {
            return Err(FluidSettingsError::InvalidPhysicalParameter);
        }
        if self.gravity.iter().any(|v| !v.is_finite()) {
            return Err(FluidSettingsError::InvalidGravity);
        }
        if !self.target_simulation_ms.is_finite() || self.target_simulation_ms <= 0.0 {
            return Err(FluidSettingsError::InvalidPerformanceTarget);
        }
        if !self.fixed_time_step.is_finite() || self.fixed_time_step <= 0.0
            || self.fixed_time_step > 1.0 / 15.0 || self.max_substeps == 0 || self.max_substeps > 8 {
            return Err(FluidSettingsError::InvalidTimeStep);
        }
        if self.bounds.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(FluidSettingsError::InvalidBounds);
        }
        Ok(())
    }

    /// Keep allocated capacity stable and lower only the active particle count
    /// when smoothed simulation cost exceeds its target.
    pub fn adaptive_particle_count(&self, measured_ms: f32) -> u32 {
        let requested = self.particle_count.min(self.max_particles);
        if !self.adaptive_quality || !measured_ms.is_finite()
            || measured_ms <= self.target_simulation_ms.max(0.1) {
            return requested;
        }
        let ratio = (self.target_simulation_ms.max(0.1) / measured_ms).sqrt().clamp(0.25, 1.0);
        ((requested as f32 * ratio) as u32).max(256).min(requested)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_bounded() {
        let s = FluidSettings::default();
        assert_eq!(s.validate(), Ok(()));
        assert!(s.particle_count <= s.max_particles);
    }

    #[test]
    fn rejects_count_above_capacity() {
        let s = FluidSettings { particle_count: 9_000, max_particles: 8_192, ..Default::default() };
        assert_eq!(s.validate(), Err(FluidSettingsError::ParticleCountExceedsCapacity));
    }

    #[test]
    fn adaptive_budget_never_exceeds_requested_count() {
        let s = FluidSettings::default();
        assert_eq!(s.adaptive_particle_count(1.0), 4_096);
        let reduced = s.adaptive_particle_count(8.0);
        assert!(reduced < 4_096 && reduced >= 256);
    }

    #[test]
    fn quality_budgets_are_monotonic() {
        assert!(FluidQuality::Low.recommended_particle_budget() < FluidQuality::Medium.recommended_particle_budget());
        assert!(FluidQuality::Medium.recommended_particle_budget() < FluidQuality::High.recommended_particle_budget());
        assert!(FluidQuality::High.recommended_particle_budget() < FluidQuality::Ultra.recommended_particle_budget());
    }
}
