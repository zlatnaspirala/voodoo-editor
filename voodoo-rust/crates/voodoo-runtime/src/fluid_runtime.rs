//! Fixed-step GPU fluid simulation ownership shared by Editor Play and packaged runtimes.
//!
//! This system owns transient GPU solvers. Only FluidSettings are persisted in project
//! entities; particle buffers, grid lists, and render bindings are recreated on load.

use std::collections::BTreeMap;

use voodoo_rhi::{RhiCommandEncoder, RhiDevice};
use crate::fluid::{FluidGpuError, FluidGpuLimits, FluidGpuSolver, FluidParticleBlock, FluidSettings};
use crate::render::VoodooRenderer;

const PARTICLE_BLOCK: [u32; 3] = [8, 8, 8];
const MEMORY_BUDGET_BYTES: u64 = 256 * 1024 * 1024;

struct FluidInstance {
    solver: FluidGpuSolver,
    accumulator: f32,
    fixed_time_step: f32,
    max_substeps: u32,
    enabled: bool,
    settings: FluidSettings,
}

fn advance_fixed_clock(
    accumulator: &mut f32,
    frame_delta: f32,
    fixed_time_step: f32,
    max_substeps: u32,
) -> u32 {
    if !frame_delta.is_finite() || frame_delta <= 0.0
        || !fixed_time_step.is_finite() || fixed_time_step <= 0.0
        || max_substeps == 0
    {
        return 0;
    }
    *accumulator += frame_delta.min(0.1);
    let available = (*accumulator / fixed_time_step).floor() as u32;
    let steps = available.min(max_substeps);
    *accumulator -= steps as f32 * fixed_time_step;
    // Drop excess whole steps instead of spiralling after a long frame.
    if *accumulator >= fixed_time_step {
        let dropped = (*accumulator / fixed_time_step).floor();
        *accumulator -= dropped * fixed_time_step;
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::advance_fixed_clock;

    #[test]
    fn fixed_clock_caps_substeps_and_discards_backlog() {
        let mut accumulator = 0.0;
        let steps = advance_fixed_clock(&mut accumulator, 0.1, 1.0 / 60.0, 2);
        assert_eq!(steps, 2);
        assert!(accumulator >= 0.0 && accumulator < 1.0 / 60.0);
    }

    #[test]
    fn fixed_clock_ignores_invalid_delta() {
        let mut accumulator = 0.01;
        assert_eq!(advance_fixed_clock(&mut accumulator, f32::NAN, 1.0 / 60.0, 2), 0);
        assert_eq!(accumulator, 0.01);
    }
}

/// Owns one GPU SPH solver per Fluid Simulation scene entity and advances each
/// from the runtime's fixed-step accumulator. Rendering consumes the live GPU
/// position buffers directly; no particle readback or per-frame allocation.
#[derive(Default)]
pub struct FluidRuntimeSystem {
    instances: BTreeMap<u64, FluidInstance>,
    definitions: BTreeMap<u64, FluidSettings>,
}

impl FluidRuntimeSystem {
    pub fn attach(
        &mut self,
        rhi: &mut dyn RhiDevice,
        renderer: &mut VoodooRenderer,
        key: u64,
        settings: &FluidSettings,
    ) -> Result<(), FluidRuntimeError> {
        self.remove(rhi, renderer, key);
        self.definitions.insert(key, settings.clone());
        if !settings.enabled {
            return Ok(());
        }
        if !rhi.caps().storage_buffers_in_vertex {
            return Err(FluidRuntimeError::Render(
                "The selected GPU backend cannot read storage buffers in the vertex stage.".into(),
            ));
        }
        let spacing = (settings.smoothing_radius * 0.28)
            .max(settings.particle_radius * 2.2);
        let block = FluidParticleBlock::falling_block(
            settings,
            PARTICLE_BLOCK,
            spacing,
            [0.0, 2.0, 0.0],
        ).map_err(FluidRuntimeError::Seed)?;
        let solver = FluidGpuSolver::new(
            rhi,
            &block.settings,
            FluidGpuLimits { memory_budget_bytes: MEMORY_BUDGET_BYTES },
            &block.positions,
            &block.velocities,
        ).map_err(FluidRuntimeError::Gpu)?;
        // Allocate the particle render pipeline and both ping-pong bind groups
        // at component creation, never lazily during a simulation frame.
        if let Err(error) = renderer.set_fluid_particles(
            rhi,
            key,
            solver.position_buffers(),
            solver.active_position_index(),
            solver.active_particle_count(),
            solver.particle_radius(),
        ) {
            solver.destroy(rhi);
            return Err(FluidRuntimeError::Render(format!("{error:?}")));
        }
        self.instances.insert(key, FluidInstance {
            solver,
            accumulator: 0.0,
            fixed_time_step: block.settings.fixed_time_step,
            max_substeps: block.settings.max_substeps,
            enabled: block.settings.enabled,
            settings: block.settings.clone(),
        });
        Ok(())
    }

    /// Record fixed simulation substeps into the current frame encoder, then
    /// publish the newest ping-pong buffer to the renderer.
    pub fn record_frame(
        &mut self,
        rhi: &mut dyn RhiDevice,
        renderer: &mut VoodooRenderer,
        encoder: &mut dyn RhiCommandEncoder,
        frame_delta: f32,
        simulate: bool,
    ) {
        for (&key, instance) in &mut self.instances {
            if !instance.enabled {
                continue;
            }
            if simulate {
                let steps = advance_fixed_clock(
                    &mut instance.accumulator,
                    frame_delta,
                    instance.fixed_time_step,
                    instance.max_substeps,
                );
                for _ in 0..steps {
                    instance.solver.record_step(rhi, encoder, instance.fixed_time_step);
                }
            }
            if let Err(error) = renderer.set_fluid_particles(
                rhi,
                key,
                instance.solver.position_buffers(),
                instance.solver.active_position_index(),
                instance.solver.active_particle_count(),
                instance.solver.particle_radius(),
            ) {
                log::warn!("[Fluid] Could not publish particle render state for {key}: {error:?}");
            }
        }
    }

    pub fn remove(
        &mut self,
        rhi: &mut dyn RhiDevice,
        renderer: &mut VoodooRenderer,
        key: u64,
    ) {
        self.definitions.remove(&key);
        if let Some(instance) = self.instances.remove(&key) {
            renderer.clear_fluid_particles(rhi, key);
            instance.solver.destroy(rhi);
        }
    }

    pub fn clear(&mut self, rhi: &mut dyn RhiDevice, renderer: &mut VoodooRenderer) {
        let mut keys: Vec<u64> = self.definitions.keys()
            .chain(self.instances.keys())
            .copied()
            .collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            self.remove(rhi, renderer, key);
        }
    }

    /// Reads a scalar property from an active or authored-disabled fluid entity.
    pub fn get_float_property(&self, key: u64, property: &str) -> Option<f32> {
        let instance = self.instances.get(&key);
        let settings = instance.map(|instance| &instance.settings)
            .or_else(|| self.definitions.get(&key))?;
        match property.trim().to_ascii_lowercase().as_str() {
            "pressure_stiffness" => Some(settings.pressure_stiffness),
            "viscosity" => Some(settings.viscosity),
            "particle_radius" => Some(settings.particle_radius),
            "rest_density" => Some(settings.rest_density),
            "particle_mass" => Some(settings.particle_mass),
            "fixed_time_step" => Some(settings.fixed_time_step),
            "max_substeps" => Some(settings.max_substeps as f32),
            "particle_count" => Some(instance.map(|i| i.solver.active_particle_count())
                .unwrap_or(settings.particle_count) as f32),
            "max_particles" => Some(settings.max_particles as f32),
            "smoothing_radius" => Some(settings.smoothing_radius),
            _ => None,
        }
    }

    /// Updates a live or authored-disabled scalar property.
    /// Structural allocation settings remain read-only while the solver is running.
    pub fn set_float_property(&mut self, key: u64, property: &str, value: f32) -> Result<(), FluidRuntimeError> {
        if !value.is_finite() { return Err(FluidRuntimeError::InvalidProperty); }
        let mut settings = self.instances.get(&key)
            .map(|instance| instance.settings.clone())
            .or_else(|| self.definitions.get(&key).cloned())
            .ok_or(FluidRuntimeError::MissingInstance)?;
        match property.trim().to_ascii_lowercase().as_str() {
            "pressure_stiffness" => settings.pressure_stiffness = value.max(0.0),
            "viscosity" => settings.viscosity = value.max(0.0),
            "particle_radius" => settings.particle_radius = value,
            "rest_density" => settings.rest_density = value,
            "particle_mass" => settings.particle_mass = value,
            "fixed_time_step" => settings.fixed_time_step = value,
            "max_substeps" => settings.max_substeps = value.round().clamp(1.0, 8.0) as u32,
            _ => return Err(FluidRuntimeError::UnknownProperty),
        }
        settings.validate().map_err(|_| FluidRuntimeError::InvalidProperty)?;
        if let Some(instance) = self.instances.get_mut(&key) {
            instance.solver.update_runtime_settings(&settings).map_err(FluidRuntimeError::Gpu)?;
            instance.fixed_time_step = settings.fixed_time_step;
            instance.max_substeps = settings.max_substeps;
            instance.settings = settings.clone();
        }
        self.definitions.insert(key, settings);
        Ok(())
    }

    pub fn get_vec3_property(&self, key: u64, property: &str) -> Option<[f32; 3]> {
        let settings = self.instances.get(&key).map(|instance| &instance.settings)
            .or_else(|| self.definitions.get(&key))?;
        match property.trim().to_ascii_lowercase().as_str() {
            "gravity" => Some(settings.gravity),
            _ => None,
        }
    }

    pub fn set_vec3_property(&mut self, key: u64, property: &str, value: [f32; 3]) -> Result<(), FluidRuntimeError> {
        if !property.trim().eq_ignore_ascii_case("gravity") {
            return Err(FluidRuntimeError::UnknownProperty);
        }
        let mut settings = self.instances.get(&key)
            .map(|instance| instance.settings.clone())
            .or_else(|| self.definitions.get(&key).cloned())
            .ok_or(FluidRuntimeError::MissingInstance)?;
        settings.gravity = value;
        settings.validate().map_err(|_| FluidRuntimeError::InvalidProperty)?;
        if let Some(instance) = self.instances.get_mut(&key) {
            instance.solver.update_runtime_settings(&settings).map_err(FluidRuntimeError::Gpu)?;
            instance.settings = settings.clone();
        }
        self.definitions.insert(key, settings);
        Ok(())
    }

    pub fn set_enabled(
        &mut self,
        rhi: &mut dyn RhiDevice,
        renderer: &mut VoodooRenderer,
        key: u64,
        enabled: bool,
    ) -> Result<(), FluidRuntimeError> {
        if let Some(instance) = self.instances.get_mut(&key) {
            if enabled {
                renderer.set_fluid_particles(
                    rhi,
                    key,
                    instance.solver.position_buffers(),
                    instance.solver.active_position_index(),
                    instance.solver.active_particle_count(),
                    instance.solver.particle_radius(),
                ).map_err(|error| FluidRuntimeError::Render(format!("{error:?}")))?;
            } else {
                renderer.clear_fluid_particles(rhi, key);
            }
            instance.enabled = enabled;
            instance.settings.enabled = enabled;
            if let Some(settings) = self.definitions.get_mut(&key) {
                settings.enabled = enabled;
            }
            return Ok(());
        }
        let mut settings = self.definitions.get(&key).cloned()
            .ok_or(FluidRuntimeError::MissingInstance)?;
        settings.enabled = enabled;
        self.definitions.insert(key, settings.clone());
        if enabled {
            self.attach(rhi, renderer, key, &settings)?;
        }
        Ok(())
    }

    /// Re-seeds the deterministic particle block while preserving live settings.
    pub fn reset(&mut self, rhi: &mut dyn RhiDevice, renderer: &mut VoodooRenderer, key: u64) -> Result<(), FluidRuntimeError> {
        let had_instance = self.instances.contains_key(&key);
        let was_enabled = self.instances.get(&key)
            .map(|instance| instance.enabled)
            .or_else(|| self.definitions.get(&key).map(|settings| settings.enabled))
            .ok_or(FluidRuntimeError::MissingInstance)?;
        // Resetting a component that has never been enabled is a no-op; do not
        // allocate visible GPU particles as a side effect of a disabled reset.
        if !had_instance && !was_enabled {
            return Ok(());
        }
        let mut settings = self.instances.get(&key)
            .map(|instance| instance.settings.clone())
            .or_else(|| self.definitions.get(&key).cloned())
            .ok_or(FluidRuntimeError::MissingInstance)?;
        // Build the deterministic seed even when the authored component is
        // disabled; restore its paused state after the resources are recreated.
        settings.enabled = true;
        self.attach(rhi, renderer, key, &settings)?;
        // The falling-block seed helper estimates equilibrium density for a
        // fresh block. Reset preserves any live rest-density override.
        if let Some(instance) = self.instances.get_mut(&key) {
            let mut restored = instance.settings.clone();
            restored.rest_density = settings.rest_density;
            instance.solver.update_runtime_settings(&restored).map_err(FluidRuntimeError::Gpu)?;
            instance.settings = restored;
        }
        if !was_enabled {
            self.set_enabled(rhi, renderer, key, false)?;
        }
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.instances.len()
    }

    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FluidRuntimeError {
    Seed(crate::fluid::FluidDemoError),
    Gpu(FluidGpuError),
    Render(String),
    MissingInstance,
    UnknownProperty,
    InvalidProperty,
}
