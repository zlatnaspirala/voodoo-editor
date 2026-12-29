use bytemuck::{bytes_of, Pod, Zeroable};
use voodoo_rhi::*;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct FluidDrawParams {
    radius: f32,
    _pad: [f32; 3],
}

/// Draws GPU-resident SPH positions as depth-correct sphere impostors.
/// Both ping-pong buffers are bound once; switching simulation state is just
/// selecting the matching persistent bind group.
pub struct FluidParticlePass {
    bgl: BindGroupLayoutHandle,
    shader: ShaderHandle,
    pipeline: RenderPipelineHandle,
    params: BufferHandle,
    bind_groups: [BindGroupHandle; 2],
}

impl FluidParticlePass {
    pub fn new(
        rhi: &mut dyn RhiDevice,
        camera_buffer: BufferHandle,
        position_buffers: [BufferHandle; 2],
    ) -> Result<Self, RhiError> {
        let bgl = rhi.create_bind_group_layout(
            "FluidParticleRenderBGL",
            &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    kind: BindingKind::UniformBuffer,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::VERTEX,
                    kind: BindingKind::StorageBuffer { read_only: true },
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    kind: BindingKind::UniformBuffer,
                },
            ],
        );
        let shader = match rhi.try_create_shader_wgsl(
            "fluid_particle_render",
            include_str!("../shaders/fluid_particles.wgsl"),
        ) {
            Ok(shader) => shader,
            Err(error) => {
                rhi.destroy_bind_group_layout(bgl);
                return Err(error);
            }
        };
        let pipeline = match rhi.try_create_render_pipeline(&RenderPipelineDescriptor {
                label: "FluidParticleRenderPipeline",
                layouts: &[bgl],
                vertex_shader: shader,
                vertex_entry: "vs_main",
                fragment_shader: Some(shader),
                fragment_entry: Some("fs_main"),
                vertex_buffers: &[],
                color_targets: &[ColorTargetDesc {
                    format: TextureFormat::Rgba16Float,
                    blend: BlendMode::Opaque,
                }],
                depth_stencil: Some(DepthStencilDesc {
                    format: TextureFormat::Depth32Float,
                    depth_write: true,
                    depth_compare: CompareFunction::LessEqual,
                }),
                cull_mode: CullMode::None,
            }) {
            Ok(pipeline) => pipeline,
            Err(error) => {
                rhi.destroy_shader(shader);
                rhi.destroy_bind_group_layout(bgl);
                return Err(error);
            }
        };
        let params = rhi.create_buffer(
            &BufferDescriptor {
                label: "FluidParticleDrawParams",
                size: std::mem::size_of::<FluidDrawParams>() as u64,
                usage: BufferUsage::UNIFORM | BufferUsage::COPY_DST,
            },
            Some(bytes_of(&FluidDrawParams {
                radius: 0.07,
                _pad: [0.0; 3],
            })),
        );
        let make_group = |rhi: &mut dyn RhiDevice, positions, label| {
            rhi.create_bind_group(
                label,
                bgl,
                &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::Buffer {
                            buffer: camera_buffer,
                            offset: 0,
                            size: None,
                        },
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Buffer {
                            buffer: positions,
                            offset: 0,
                            size: None,
                        },
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Buffer {
                            buffer: params,
                            offset: 0,
                            size: None,
                        },
                    },
                ],
            )
        };
        let bind_groups = [
            make_group(rhi, position_buffers[0], "FluidParticleStateA"),
            make_group(rhi, position_buffers[1], "FluidParticleStateB"),
        ];
        Ok(Self {
            bgl,
            shader,
            pipeline,
            params,
            bind_groups,
        })
    }

    pub fn execute(
        &self,
        rhi: &mut dyn RhiDevice,
        encoder: &mut dyn RhiCommandEncoder,
        active_state: usize,
        particle_count: u32,
        radius: f32,
        color_view: TextureViewHandle,
        depth_view: TextureViewHandle,
    ) {
        if particle_count == 0 {
            return;
        }
        let params = FluidDrawParams {
            radius: radius.max(0.001),
            _pad: [0.0; 3],
        };
        rhi.write_buffer(self.params, 0, bytes_of(&params));
        let color_attachments = [ColorAttachment {
            view: color_view,
            load: LoadOp::Load,
            store: true,
        }];
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: "FluidParticleRenderPass",
            color_attachments: &color_attachments,
            depth_attachment: Some(DepthAttachment {
                view: depth_view,
                depth_load: LoadOp::Load,
                depth_store: true,
            }),
        });
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, self.bind_groups[active_state.min(1)]);
        pass.draw(6, particle_count, 0, 0);
    }

    pub fn destroy(self, rhi: &mut dyn RhiDevice) {
        for bind_group in self.bind_groups {
            rhi.destroy_bind_group(bind_group);
        }
        rhi.destroy_buffer(self.params);
        rhi.destroy_render_pipeline(self.pipeline);
        rhi.destroy_bind_group_layout(self.bgl);
        rhi.destroy_shader(self.shader);
    }
}

#[cfg(test)]
mod shader_tests {
    #[test]
    fn fluid_particle_shader_validates_both_stages() {
        let module = naga::front::wgsl::parse_str(include_str!("../shaders/fluid_particles.wgsl"))
            .expect("fluid particle WGSL must parse");
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).expect("fluid particle WGSL must validate");
        assert!(module.entry_points.iter().any(|entry| entry.name == "vs_main"));
        assert!(module.entry_points.iter().any(|entry| entry.name == "fs_main"));
    }
}
