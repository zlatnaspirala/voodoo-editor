use crate::FluidSettings;

/// Deterministic initial state for the first GPU solver smoke scene.
/// This is seed data only; the live particle simulation remains GPU-resident.
#[derive(Debug, Clone)]
pub struct FluidParticleBlock {
    pub settings: FluidSettings,
    pub positions: Vec<[f32; 4]>,
    pub velocities: Vec<[f32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidDemoError {
    InvalidDimensions,
    InvalidSpacing,
    InvalidCenter,
    CapacityTooSmall,
    BlockOutsideBounds,
    InvalidDensityEstimate,
}

impl FluidParticleBlock {
    /// Creates a centered lattice block with zero initial velocity.
    ///
    /// The rest density is estimated from the same poly6 kernel and lattice
    /// spacing used by the SPH solver, so the block starts near equilibrium
    /// instead of receiving an enormous artificial pressure impulse.
    pub fn falling_block(
        base: &FluidSettings,
        dimensions: [u32; 3],
        spacing: f32,
        center: [f32; 3],
    ) -> Result<Self, FluidDemoError> {
        if dimensions.iter().any(|&v| v == 0) {
            return Err(FluidDemoError::InvalidDimensions);
        }
        if !spacing.is_finite()
            || spacing <= 0.0
            || spacing < base.particle_radius * 2.0
            || base.smoothing_radius / spacing > 64.0
        {
            return Err(FluidDemoError::InvalidSpacing);
        }
        if center.iter().any(|v| !v.is_finite()) {
            return Err(FluidDemoError::InvalidCenter);
        }
        let count = dimensions[0]
            .checked_mul(dimensions[1])
            .and_then(|v| v.checked_mul(dimensions[2]))
            .ok_or(FluidDemoError::InvalidDimensions)?;
        if count > base.max_particles || count > 262_144 {
            return Err(FluidDemoError::CapacityTooSmall);
        }

        let half_extent = [
            (dimensions[0] - 1) as f32 * spacing * 0.5,
            (dimensions[1] - 1) as f32 * spacing * 0.5,
            (dimensions[2] - 1) as f32 * spacing * 0.5,
        ];
        for axis in 0..3 {
            let limit = base.bounds[axis] * 0.5 - base.particle_radius;
            if !limit.is_finite()
                || center[axis] - half_extent[axis] < -limit
                || center[axis] + half_extent[axis] > limit
            {
                return Err(FluidDemoError::BlockOutsideBounds);
            }
        }

        let mut settings = base.clone();
        settings.particle_count = count;
        settings.rest_density = estimate_lattice_density(
            settings.smoothing_radius,
            spacing,
            settings.particle_mass,
        );
        if !settings.rest_density.is_finite() || settings.rest_density <= 0.0 {
            return Err(FluidDemoError::InvalidDensityEstimate);
        }
        settings.validate().map_err(|_| FluidDemoError::InvalidDensityEstimate)?;

        let mut positions = Vec::with_capacity(count as usize);
        for z in 0..dimensions[2] {
            for y in 0..dimensions[1] {
                for x in 0..dimensions[0] {
                    positions.push([
                        center[0] + (x as f32 - (dimensions[0] - 1) as f32 * 0.5) * spacing,
                        center[1] + (y as f32 - (dimensions[1] - 1) as f32 * 0.5) * spacing,
                        center[2] + (z as f32 - (dimensions[2] - 1) as f32 * 0.5) * spacing,
                        1.0,
                    ]);
                }
            }
        }
        let velocities = vec![[0.0, 0.0, 0.0, 0.0]; count as usize];

        Ok(Self { settings, positions, velocities })
    }
}

fn estimate_lattice_density(smoothing_radius: f32, spacing: f32, particle_mass: f32) -> f32 {
    let h = smoothing_radius;
    let reach = (h / spacing).ceil() as i32;
    let h2 = h * h;
    let kernel_scale = 315.0 / (64.0 * std::f32::consts::PI * h.powi(9));
    let mut density = 0.0;
    for z in -reach..=reach {
        for y in -reach..=reach {
            for x in -reach..=reach {
                let r2 = (x * x + y * y + z * z) as f32 * spacing * spacing;
                if r2 < h2 {
                    density += particle_mass * kernel_scale * (h2 - r2).powi(3);
                }
            }
        }
    }
    density
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falling_block_is_deterministic_and_starts_at_rest() {
        let base = FluidSettings::default();
        let a = FluidParticleBlock::falling_block(&base, [8, 8, 8], 0.14, [0.0, 2.0, 0.0]).unwrap();
        let b = FluidParticleBlock::falling_block(&base, [8, 8, 8], 0.14, [0.0, 2.0, 0.0]).unwrap();
        assert_eq!(a.positions.len(), 512);
        assert_eq!(a.positions, b.positions);
        assert_eq!(a.velocities, b.velocities);
        assert_eq!(a.settings.particle_count, 512);
        assert!((a.settings.rest_density - 7.28).abs() < 0.1);
        assert!(a.positions.iter().all(|p| p[1] > 1.5 && p[1] < 2.5));
    }

    #[test]
    fn finite_block_density_and_clamped_pressure_are_finite_and_stable() {
        let base = FluidSettings::default();
        let block = FluidParticleBlock::falling_block(
            &base, [8, 8, 8], 0.14, [0.0, 2.0, 0.0],
        ).unwrap();
        let h = block.settings.smoothing_radius;
        let h2 = h * h;
        let kernel_scale = 315.0 / (64.0 * std::f32::consts::PI * h.powi(9));
        let mut min_density = f32::INFINITY;
        let mut max_density = 0.0_f32;
        let mut max_pressure = 0.0_f32;
        for particle in &block.positions {
            let mut density = 0.0_f32;
            for neighbor in &block.positions {
                let dx = particle[0] - neighbor[0];
                let dy = particle[1] - neighbor[1];
                let dz = particle[2] - neighbor[2];
                let r2 = dx * dx + dy * dy + dz * dz;
                if r2 < h2 {
                    density += block.settings.particle_mass * kernel_scale * (h2 - r2).powi(3);
                }
            }
            assert!(density.is_finite() && density > 0.0);
            min_density = min_density.min(density);
            max_density = max_density.max(density);
            // Tensile (negative) pressure is clamped to zero by the GPU solver.
            let pressure = (block.settings.pressure_stiffness
                * (density - block.settings.rest_density)).max(0.0);
            assert!(pressure.is_finite());
            max_pressure = max_pressure.max(pressure);
        }
        assert!(min_density < max_density);
        assert!(max_density <= block.settings.rest_density * 1.001);
        assert!(max_pressure <= block.settings.pressure_stiffness * block.settings.rest_density * 0.001);
        assert!(block.velocities.iter().all(|velocity| velocity == &[0.0; 4]));
    }

    #[test]
    fn falling_block_rejects_seed_outside_domain() {
        let result = FluidParticleBlock::falling_block(
            &FluidSettings::default(),
            [8, 8, 8],
            0.14,
            [0.0, 4.0, 0.0],
        );
        assert_eq!(result.unwrap_err(), FluidDemoError::BlockOutsideBounds);
    }
}
