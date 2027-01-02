use bytemuck::{bytes_of, Pod, Zeroable};
use voodoo_rhi::*;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireVolumeSettings {
    pub center: [f32; 3],
    pub radius: f32,
    pub heat: f32,
    pub density: f32,
    pub emission: f32,
    pub turbulence: f32,
    pub wind: [f32; 3],
}

impl Default for FireVolumeSettings {
    fn default() -> Self {
        Self {
            center: [0.0, 1.0, 0.0],
            radius: 1.5,
            heat: 1.0,
            density: 1.0,
            emission: 3.0,
            turbulence: 1.0,
            wind: [0.12, 0.0, 0.0],
        }
    }
}

impl FireVolumeSettings {
    /// Clamp authored values before they reach shader math or GPU uniforms.
    pub fn validated(mut self) -> Self {
        for value in &mut self.center {
            if !value.is_finite() { *value = 0.0; }
        }
        for value in &mut self.wind {
            if !value.is_finite() { *value = 0.0; }
        }
        self.radius = finite_or(self.radius, 1.5).clamp(0.05, 1000.0);
        self.heat = finite_or(self.heat, 1.0).clamp(0.1, 4.0);
        self.density = finite_or(self.density, 1.0).clamp(0.0, 8.0);
        self.emission = finite_or(self.emission, 3.0).clamp(0.0, 32.0);
        self.turbulence = finite_or(self.turbulence, 1.0).clamp(0.0, 8.0);
        self
    }
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct FireDrawParams {
    center_radius: [f32; 4],
    heat_density_emission_turbulence: [f32; 4],
    wind_pad: [f32; 4],
}

/// Draws a bounded procedural fire volume into scene HDR. The fullscreen
/// triangle is intentionally a first-stage prototype; the shader rejects
/// pixels outside the sphere before entering its bounded raymarch loop.
pub struct FireVolumePass {
    bgl: BindGroupLayoutHandle,
    shader: ShaderHandle,
    pipeline: RenderPipelineHandle,
    params: BufferHandle,
    bind_group: BindGroupHandle,
}

impl FireVolumePass {
    pub fn new(rhi: &mut dyn RhiDevice, camera_buffer: BufferHandle) -> Result<Self, RhiError> {
        let bgl = rhi.create_bind_group_layout(
            "FireVolumeBGL",
            &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    kind: BindingKind::UniformBuffer,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    kind: BindingKind::UniformBuffer,
                },
            ],
        );
        let shader = match rhi.try_create_shader_wgsl(
            "fire_volume",
            include_str!("../shaders/fire_volume.wgsl"),
        ) {
            Ok(shader) => shader,
            Err(error) => {
                rhi.destroy_bind_group_layout(bgl);
                return Err(error);
            }
        };
        let pipeline = match rhi.try_create_render_pipeline(&RenderPipelineDescriptor {
            label: "FireVolumePipeline",
            layouts: &[bgl],
            vertex_shader: shader,
            vertex_entry: "vs_main",
            fragment_shader: Some(shader),
            fragment_entry: Some("fs_main"),
            vertex_buffers: &[],
            color_targets: &[ColorTargetDesc {
                format: TextureFormat::Rgba16Float,
                blend: BlendMode::Additive,
            }],
            depth_stencil: Some(DepthStencilDesc {
                format: TextureFormat::Depth32Float,
                depth_write: false,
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
                label: "FireVolumeParams",
                size: std::mem::size_of::<FireDrawParams>() as u64,
                usage: BufferUsage::UNIFORM | BufferUsage::COPY_DST,
            },
            Some(bytes_of(&FireDrawParams::zeroed())),
        );
        let bind_group = rhi.create_bind_group(
            "FireVolumeBindGroup",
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
                        buffer: params,
                        offset: 0,
                        size: None,
                    },
                },
            ],
        );
        Ok(Self { bgl, shader, pipeline, params, bind_group })
    }

    pub fn execute(
        &self,
        rhi: &mut dyn RhiDevice,
        encoder: &mut dyn RhiCommandEncoder,
        settings: FireVolumeSettings,
        color_view: TextureViewHandle,
        depth_view: TextureViewHandle,
    ) {
        let settings = settings.validated();
        let params = FireDrawParams {
            center_radius: [
                settings.center[0], settings.center[1], settings.center[2], settings.radius,
            ],
            heat_density_emission_turbulence: [
                settings.heat, settings.density, settings.emission, settings.turbulence,
            ],
            wind_pad: [settings.wind[0], settings.wind[1], settings.wind[2], 0.0],
        };
        rhi.write_buffer(self.params, 0, bytes_of(&params));
        let color_attachments = [ColorAttachment {
            view: color_view,
            load: LoadOp::Load,
            store: true,
        }];
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: "FireVolumeRenderPass",
            color_attachments: &color_attachments,
            depth_attachment: Some(DepthAttachment {
                view: depth_view,
                depth_load: LoadOp::Load,
                depth_store: true,
            }),
        });
        pass.set_pipeline(self.pipeline);
        pass.set_bind_group(0, self.bind_group);
        pass.draw(3, 1, 0, 0);
    }

    pub fn destroy(self, rhi: &mut dyn RhiDevice) {
        rhi.destroy_bind_group(self.bind_group);
        rhi.destroy_buffer(self.params);
        rhi.destroy_render_pipeline(self.pipeline);
        rhi.destroy_bind_group_layout(self.bgl);
        rhi.destroy_shader(self.shader);
    }
}

#[cfg(test)]
mod tests {
    use super::FireVolumeSettings;

    #[test]
    fn fire_settings_reject_non_finite_values_and_clamp_ranges() {
        let settings = FireVolumeSettings {
            center: [f32::NAN, 2.0, f32::INFINITY],
            radius: -10.0,
            heat: f32::NAN,
            density: 99.0,
            emission: -1.0,
            turbulence: f32::INFINITY,
            wind: [f32::NAN, 1.0, 0.0],
        }.validated();

        assert_eq!(settings.center, [0.0, 2.0, 0.0]);
        assert_eq!(settings.radius, 0.05);
        assert_eq!(settings.heat, 1.0);
        assert_eq!(settings.density, 8.0);
        assert_eq!(settings.emission, 0.0);
        assert_eq!(settings.turbulence, 1.0);
        assert_eq!(settings.wind, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn fire_volume_shader_parses_and_validates() {
        let source = include_str!("../shaders/fire_volume.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("fire WGSL parse failed: {}", error.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("fire WGSL must validate");
        assert!(module.entry_points.iter().any(|entry| entry.name == "vs_main"));
        assert!(module.entry_points.iter().any(|entry| entry.name == "fs_main"));
    }
}
