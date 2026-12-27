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
}

/// Owns one GPU SPH solver per Fluid Simulation scene entity and advances each
/// from the runtime's fixed-step accumulator. Rendering consumes the live GPU
/// position buffers directly; no particle readback or per-frame allocation.
#[derive(Default)]
pub struct FluidRuntimeSystem {
    instances: BTreeMap<u64, FluidInstance>,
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
        if !settings.enabled {
            return Ok(());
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
        self.instances.insert(key, FluidInstance {
            solver,
            accumulator: 0.0,
            fixed_time_step: block.settings.fixed_time_step,
            max_substeps: block.settings.max_substeps,
            enabled: block.settings.enabled,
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
                instance.accumulator += frame_delta.clamp(0.0, 0.1);
                let mut steps = 0;
                while instance.accumulator >= instance.fixed_time_step
                    && steps < instance.max_substeps
                {
                    instance.solver.record_step(rhi, encoder, instance.fixed_time_step);
                    instance.accumulator -= instance.fixed_time_step;
                    steps += 1;
                }
                // Drop excess whole steps instead of spiralling after a long frame.
                if instance.accumulator >= instance.fixed_time_step {
                    let dropped = (instance.accumulator / instance.fixed_time_step).floor();
                    instance.accumulator -= dropped * instance.fixed_time_step;
                }
            }
            renderer.set_fluid_particles(
                rhi,
                key,
                instance.solver.position_buffers(),
                instance.solver.active_position_index(),
                instance.solver.active_particle_count(),
                instance.solver.particle_radius(),
            );
        }
    }

    pub fn remove(
        &mut self,
        rhi: &mut dyn RhiDevice,
        renderer: &mut VoodooRenderer,
        key: u64,
    ) {
        if let Some(instance) = self.instances.remove(&key) {
            renderer.clear_fluid_particles(rhi, key);
            instance.solver.destroy(rhi);
        }
    }

    pub fn clear(&mut self, rhi: &mut dyn RhiDevice, renderer: &mut VoodooRenderer) {
        let keys: Vec<u64> = self.instances.keys().copied().collect();
        for key in keys {
            self.remove(rhi, renderer, key);
        }
    }

    pub fn len(&self) -> usize {
        self.instances.len()
    }

    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidRuntimeError {
    Seed(crate::fluid::FluidDemoError),
    Gpu(FluidGpuError),
}
