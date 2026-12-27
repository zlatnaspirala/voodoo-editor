use bytemuck::{bytes_of, cast_slice, Pod, Zeroable};
use voodoo_rhi::*;

use crate::FluidSettings;

const WORKGROUP_SIZE: u32 = 64;
const MAX_GRID_CELLS: u32 = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidGpuError {
    InvalidSettings,
    ComputeUnsupported,
    StorageLimitTooSmall,
    MemoryBudgetExceeded,
    GridTooLarge,
    ResourceCreation,
    StorageBindingCountTooSmall,
}

/// Application memory budget. Adapter storage limits are queried from DeviceCaps.
#[derive(Debug, Clone, Copy)]
pub struct FluidGpuLimits {
    pub memory_budget_bytes: u64,
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuParams {
    counts: [u32; 4],
    grid: [u32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    gravity: [f32; 4],
    bounds: [f32; 4],
}

struct GpuState {
    positions: BufferHandle,
    velocities: BufferHandle,
    bind_group: BindGroupHandle,
}

/// GPU-resident SPH state. Capacity allocations and bind groups are created
/// once; each simulation step only updates the small uniform and records
/// compute dispatches. The two states avoid in-place position/velocity races.
pub struct FluidGpuSolver {
    bgl: BindGroupLayoutHandle,
    params: BufferHandle,
    density_pressure: BufferHandle,
    cell_heads: BufferHandle,
    next_particle: BufferHandle,
    forces: BufferHandle,
    clear_pipeline: ComputePipelineHandle,
    insert_pipeline: ComputePipelineHandle,
    density_pipeline: ComputePipelineHandle,
    force_pipeline: ComputePipelineHandle,
    integrate_pipeline: ComputePipelineHandle,
    shader: ShaderHandle,
    states: [GpuState; 2],
    capacity: u32,
    max_live_particles: u32,
    cell_count: u32,
    grid: [u32; 3],
    active_state: usize,
    settings: FluidSettings,
}

fn validate_memory_limits(
    largest_binding: u64,
    total_bytes: u64,
    max_storage_binding: u64,
    memory_budget: u64,
) -> Result<(), FluidGpuError> {
    if largest_binding > max_storage_binding {
        return Err(FluidGpuError::StorageLimitTooSmall);
    }
    if total_bytes > memory_budget {
        return Err(FluidGpuError::MemoryBudgetExceeded);
    }
    Ok(())
}

impl FluidGpuSolver {
    pub fn new(
        rhi: &mut dyn RhiDevice,
        settings: &FluidSettings,
        limits: FluidGpuLimits,
        initial_positions: &[[f32; 4]],
        initial_velocities: &[[f32; 4]],
    ) -> Result<Self, FluidGpuError> {
        settings.validate().map_err(|_| FluidGpuError::InvalidSettings)?;
        let caps = rhi.caps();
        if !caps.compute_supported {
            return Err(FluidGpuError::ComputeUnsupported);
        }
        if caps.max_storage_buffer_binding_size == 0 {
            return Err(FluidGpuError::StorageLimitTooSmall);
        }
        if caps.max_storage_buffers_per_shader_stage < 8 {
            return Err(FluidGpuError::StorageBindingCountTooSmall);
        }
        if limits.memory_budget_bytes == 0 {
            return Err(FluidGpuError::MemoryBudgetExceeded);
        }
        let capacity = settings.max_particles;
        if initial_positions.len() != settings.particle_count as usize
            || (!initial_velocities.is_empty()
                && initial_velocities.len() != settings.particle_count as usize)
        {
            return Err(FluidGpuError::InvalidSettings);
        }

        let h = settings.smoothing_radius;
        let grid = [
            (settings.bounds[0] / h).ceil().max(1.0) as u32,
            (settings.bounds[1] / h).ceil().max(1.0) as u32,
            (settings.bounds[2] / h).ceil().max(1.0) as u32,
        ];
        let cell_count = grid[0]
            .checked_mul(grid[1])
            .and_then(|v| v.checked_mul(grid[2]))
            .ok_or(FluidGpuError::GridTooLarge)?;
        if cell_count == 0 || cell_count > MAX_GRID_CELLS {
            return Err(FluidGpuError::GridTooLarge);
        }

        let particle_bytes = (capacity as u64)
            .checked_mul(16)
            .ok_or(FluidGpuError::MemoryBudgetExceeded)?;
        let density_bytes = (capacity as u64)
            .checked_mul(8)
            .ok_or(FluidGpuError::MemoryBudgetExceeded)?;
        let cell_bytes = (cell_count as u64)
            .checked_mul(4)
            .ok_or(FluidGpuError::MemoryBudgetExceeded)?;
        let total_bytes = particle_bytes
            .checked_mul(5) // two position + two velocity + force buffers
            .and_then(|v| v.checked_add(density_bytes))
            .and_then(|v| v.checked_add(cell_bytes))
            .and_then(|v| v.checked_add(particle_bytes)) // linked-list next indices
            .and_then(|v| v.checked_add(256)) // uniforms and alignment headroom
            .ok_or(FluidGpuError::MemoryBudgetExceeded)?;
        let largest_binding = particle_bytes.max(density_bytes).max(cell_bytes);
        validate_memory_limits(
            largest_binding,
            total_bytes,
            caps.max_storage_buffer_binding_size,
            limits.memory_budget_bytes,
        )?;

        let shader = rhi
            .try_create_shader_wgsl("voodoo-fluid-sph", include_str!("../shaders/fluid_sph.wgsl"))
            .map_err(|_| FluidGpuError::ResourceCreation)?;
        let bgl = rhi.create_bind_group_layout("FluidSphBGL", &[
            BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::COMPUTE, kind: BindingKind::UniformBuffer },
            BindGroupLayoutEntry { binding: 1, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: true } },
            BindGroupLayoutEntry { binding: 2, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: true } },
            BindGroupLayoutEntry { binding: 3, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: false } },
            BindGroupLayoutEntry { binding: 4, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: false } },
            BindGroupLayoutEntry { binding: 5, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: false } },
            BindGroupLayoutEntry { binding: 6, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: false } },
            BindGroupLayoutEntry { binding: 7, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: false } },
            BindGroupLayoutEntry { binding: 8, visibility: ShaderStages::COMPUTE, kind: BindingKind::StorageBuffer { read_only: false } },
        ]);
        let pipeline = |rhi: &mut dyn RhiDevice, label: &str, entry_point: &str| {
            rhi.try_create_compute_pipeline(&ComputePipelineDescriptor {
                label,
                layouts: &[bgl],
                shader,
                entry_point,
            }).map_err(|_| FluidGpuError::ResourceCreation)
        };
        let clear_pipeline = pipeline(rhi, "FluidClearGrid", "clear_grid")?;
        let insert_pipeline = pipeline(rhi, "FluidInsertParticles", "insert_particles")?;
        let density_pipeline = pipeline(rhi, "FluidDensityPressure", "compute_density_pressure")?;
        let force_pipeline = pipeline(rhi, "FluidPressureViscosity", "compute_forces")?;
        let integrate_pipeline = pipeline(rhi, "FluidIntegrate", "integrate_particles")?;

        let params = rhi.create_buffer(&BufferDescriptor {
            label: "FluidSphParams",
            size: std::mem::size_of::<GpuParams>() as u64,
            usage: BufferUsage::UNIFORM | BufferUsage::COPY_DST,
        }, None);
        let density_pressure = rhi.create_buffer(&BufferDescriptor {
            label: "FluidDensityPressure",
            size: density_bytes,
            usage: BufferUsage::STORAGE,
        }, None);
        let cell_heads = rhi.create_buffer(&BufferDescriptor {
            label: "FluidCellHeads",
            size: cell_bytes,
            usage: BufferUsage::STORAGE,
        }, None);
        let next_particle = rhi.create_buffer(&BufferDescriptor {
            label: "FluidNextParticle",
            size: particle_bytes,
            usage: BufferUsage::STORAGE,
        }, None);
        let forces = rhi.create_buffer(&BufferDescriptor {
            label: "FluidForces",
            size: particle_bytes,
            usage: BufferUsage::STORAGE,
        }, None);

        let mut positions = vec![[0.0_f32; 4]; capacity as usize];
        let mut velocities = vec![[0.0_f32; 4]; capacity as usize];
        positions[..initial_positions.len()].copy_from_slice(initial_positions);
        velocities[..initial_velocities.len()].copy_from_slice(initial_velocities);
        let position_bytes = cast_slice(&positions);
        let velocity_bytes = cast_slice(&velocities);
        let make_state = |rhi: &mut dyn RhiDevice, suffix: &str| {
            let pos = rhi.create_buffer(&BufferDescriptor {
                label: if suffix == "A" { "FluidPositionsA" } else { "FluidPositionsB" },
                size: particle_bytes,
                usage: BufferUsage::STORAGE | BufferUsage::COPY_DST,
            }, Some(position_bytes));
            let vel = rhi.create_buffer(&BufferDescriptor {
                label: if suffix == "A" { "FluidVelocitiesA" } else { "FluidVelocitiesB" },
                size: particle_bytes,
                usage: BufferUsage::STORAGE | BufferUsage::COPY_DST,
            }, Some(velocity_bytes));
            (pos, vel)
        };
        let (pos_a, vel_a) = make_state(rhi, "A");
        let (pos_b, vel_b) = make_state(rhi, "B");

        let make_bind_group = |rhi: &mut dyn RhiDevice, input_pos, input_vel, output_pos, output_vel, label| {
            rhi.create_bind_group(label, bgl, &[
                BindGroupEntry { binding: 0, resource: BindingResource::Buffer { buffer: params, offset: 0, size: None } },
                BindGroupEntry { binding: 1, resource: BindingResource::Buffer { buffer: input_pos, offset: 0, size: None } },
                BindGroupEntry { binding: 2, resource: BindingResource::Buffer { buffer: input_vel, offset: 0, size: None } },
                BindGroupEntry { binding: 3, resource: BindingResource::Buffer { buffer: output_pos, offset: 0, size: None } },
                BindGroupEntry { binding: 4, resource: BindingResource::Buffer { buffer: output_vel, offset: 0, size: None } },
                BindGroupEntry { binding: 5, resource: BindingResource::Buffer { buffer: density_pressure, offset: 0, size: None } },
                BindGroupEntry { binding: 6, resource: BindingResource::Buffer { buffer: cell_heads, offset: 0, size: None } },
                BindGroupEntry { binding: 7, resource: BindingResource::Buffer { buffer: next_particle, offset: 0, size: None } },
                BindGroupEntry { binding: 8, resource: BindingResource::Buffer { buffer: forces, offset: 0, size: None } },
            ])
        };
        let state_a = GpuState {
            positions: pos_a,
            velocities: vel_a,
            bind_group: make_bind_group(rhi, pos_a, vel_a, pos_b, vel_b, "FluidSphAtoB"),
        };
        let state_b = GpuState {
            positions: pos_b,
            velocities: vel_b,
            bind_group: make_bind_group(rhi, pos_b, vel_b, pos_a, vel_a, "FluidSphBtoA"),
        };

        Ok(Self {
            bgl,
            params,
            density_pressure,
            cell_heads,
            next_particle,
            forces,
            clear_pipeline,
            insert_pipeline,
            density_pipeline,
            force_pipeline,
            integrate_pipeline,
            shader,
            states: [state_a, state_b],
            capacity,
            max_live_particles: settings.particle_count,
            cell_count,
            grid,
            active_state: 0,
            settings: settings.clone(),
        })
    }

    pub fn capacity(&self) -> u32 { self.capacity }
    pub fn active_particle_count(&self) -> u32 { self.settings.particle_count.min(self.capacity) }
    pub fn set_active_particle_count(&mut self, count: u32) -> Result<(), FluidGpuError> {
        if count > self.max_live_particles {
            return Err(FluidGpuError::InvalidSettings);
        }
        self.settings.particle_count = count;
        Ok(())
    }
    pub fn current_position_buffer(&self) -> BufferHandle { self.states[self.active_state].positions }
    pub fn position_buffers(&self) -> [BufferHandle; 2] {
        [self.states[0].positions, self.states[1].positions]
    }
    pub fn active_position_index(&self) -> usize { self.active_state }
    pub fn particle_radius(&self) -> f32 { self.settings.particle_radius }
    pub fn current_velocity_buffer(&self) -> BufferHandle { self.states[self.active_state].velocities }

    /// Records one fixed simulation step. Call once per fixed substep.
    pub fn record_step(
        &mut self,
        rhi: &mut dyn RhiDevice,
        encoder: &mut dyn RhiCommandEncoder,
        delta_seconds: f32,
    ) {
        let count = self.active_particle_count();
        if count == 0 || !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return;
        }
        let params = GpuParams {
            counts: [count, self.cell_count, self.grid[0], self.grid[1]],
            grid: [self.grid[2], self.settings.particle_radius.to_bits(), 0, 0],
            params0: [
                delta_seconds.min(self.settings.fixed_time_step),
                self.settings.smoothing_radius,
                self.settings.rest_density,
                self.settings.pressure_stiffness,
            ],
            params1: [self.settings.viscosity, self.settings.particle_mass, 0.0, 0.0],
            gravity: [self.settings.gravity[0], self.settings.gravity[1], self.settings.gravity[2], 0.0],
            bounds: [self.settings.bounds[0], self.settings.bounds[1], self.settings.bounds[2], 0.0],
        };
        rhi.write_buffer(self.params, 0, bytes_of(&params));
        let state = &self.states[self.active_state];
        let bind_group = state.bind_group;
        let dispatch_particles = count.div_ceil(WORKGROUP_SIZE);
        let dispatch_cells = self.cell_count.div_ceil(WORKGROUP_SIZE);
        for (pipeline, groups, label) in [
            (self.clear_pipeline, dispatch_cells, "FluidClearGrid"),
            (self.insert_pipeline, dispatch_particles, "FluidInsert"),
            (self.density_pipeline, dispatch_particles, "FluidDensity"),
            (self.force_pipeline, dispatch_particles, "FluidForces"),
            (self.integrate_pipeline, dispatch_particles, "FluidIntegrate"),
        ] {
            let mut pass = encoder.begin_compute_pass(label);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind_group);
            pass.dispatch_workgroups(groups, 1, 1);
        }
        self.active_state = 1 - self.active_state;
    }

    /// Applies live, non-structural settings without reallocating GPU resources.
    /// Grid dimensions, smoothing radius and allocation capacity remain fixed.
    pub fn update_runtime_settings(&mut self, settings: &FluidSettings) -> Result<(), FluidGpuError> {
        settings.validate().map_err(|_| FluidGpuError::InvalidSettings)?;
        if settings.max_particles != self.capacity
            || settings.particle_count > self.max_live_particles
            || settings.smoothing_radius != self.settings.smoothing_radius
            || settings.bounds != self.settings.bounds
        {
            return Err(FluidGpuError::InvalidSettings);
        }
        self.settings = settings.clone();
        Ok(())
    }

    /// Releases all solver-owned GPU resources. Call only after its last recorded
    /// command buffer has been submitted.
    pub fn destroy(self, rhi: &mut dyn RhiDevice) {
        rhi.destroy_compute_pipeline(self.clear_pipeline);
        rhi.destroy_compute_pipeline(self.insert_pipeline);
        rhi.destroy_compute_pipeline(self.density_pipeline);
        rhi.destroy_compute_pipeline(self.force_pipeline);
        rhi.destroy_compute_pipeline(self.integrate_pipeline);
        for state in self.states {
            rhi.destroy_bind_group(state.bind_group);
            rhi.destroy_buffer(state.positions);
            rhi.destroy_buffer(state.velocities);
        }
        for buffer in [
            self.params,
            self.density_pressure,
            self.cell_heads,
            self.next_particle,
            self.forces,
        ] {
            rhi.destroy_buffer(buffer);
        }
        rhi.destroy_bind_group_layout(self.bgl);
        rhi.destroy_shader(self.shader);
    }
}

impl std::fmt::Debug for FluidGpuSolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FluidGpuSolver")
            .field("capacity", &self.capacity)
            .field("active_particle_count", &self.active_particle_count())
            .field("cell_count", &self.cell_count)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_layout_is_uniform_aligned() {
        assert_eq!(std::mem::size_of::<GpuParams>(), 96);
        assert_eq!(std::mem::align_of::<GpuParams>(), 16);
    }

    #[test]
    fn grid_cell_count_is_bounded_for_default_settings() {
        let settings = FluidSettings::default();
        let h = settings.smoothing_radius;
        let x = (settings.bounds[0] / h).ceil() as u32;
        let y = (settings.bounds[1] / h).ceil() as u32;
        let z = (settings.bounds[2] / h).ceil() as u32;
        assert!(x * y * z <= MAX_GRID_CELLS);
    }

    #[test]
    fn invalid_adapter_limit_is_rejected() {
        assert_eq!(
            validate_memory_limits(4096, 8192, 2048, 16384),
            Err(FluidGpuError::StorageLimitTooSmall)
        );
        assert_eq!(
            validate_memory_limits(4096, 8192, 8192, 4096),
            Err(FluidGpuError::MemoryBudgetExceeded)
        );
        assert_eq!(validate_memory_limits(4096, 8192, 8192, 8192), Ok(()));
    }
}

#[cfg(test)]
mod shader_tests {
    #[test]
    fn fluid_sph_shader_validates_all_compute_entry_points() {
        let module = naga::front::wgsl::parse_str(include_str!("../shaders/fluid_sph.wgsl"))
            .expect("fluid SPH WGSL must parse");
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).expect("fluid SPH WGSL must validate");
        for name in [
            "clear_grid",
            "insert_particles",
            "compute_density_pressure",
            "compute_forces",
            "integrate_particles",
        ] {
            assert!(module.entry_points.iter().any(|entry| entry.name == name), "missing WGSL entry point {name}");
        }
    }
}
