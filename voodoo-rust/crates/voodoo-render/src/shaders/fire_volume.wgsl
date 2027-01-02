struct CameraUniforms {
    view: mat4x4<f32>,
    proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    frustum_planes: array<vec4<f32>, 6>,
    position_time: vec4<f32>,
    screen_near_far: vec4<f32>,
};

struct FireParams {
    center_radius: vec4<f32>,
    heat_density_emission_turbulence: vec4<f32>,
    wind_pad: vec4<f32>,
};

@group(0) @binding(0) var<uniform> cam: CameraUniforms;
@group(0) @binding(1) var<uniform> fire: FireParams;

struct VsOut {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VsOut {
    // One oversized triangle covers the viewport; the fragment shader cheaply
    // rejects rays that do not intersect this fire volume's bounding sphere.
    let positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    var out: VsOut;
    out.position = vec4<f32>(positions[vertex_index], 0.0, 1.0);
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn hash_noise(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

@fragment
fn fs_main(@builtin(position) pixel: vec4<f32>) -> FsOut {
    let resolution = max(cam.screen_near_far.xy, vec2<f32>(1.0));
    let ndc = vec2<f32>(
        pixel.x / resolution.x * 2.0 - 1.0,
        1.0 - pixel.y / resolution.y * 2.0
    );
    let near_h = cam.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let far_h = cam.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    let near_world = near_h.xyz / max(abs(near_h.w), 0.00001) * sign(near_h.w);
    let far_world = far_h.xyz / max(abs(far_h.w), 0.00001) * sign(far_h.w);
    let ray_origin = cam.position_time.xyz;
    let ray_dir = normalize(far_world - near_world);

    let center = fire.center_radius.xyz;
    let radius = max(fire.center_radius.w, 0.05);
    let oc = ray_origin - center;
    let b = dot(oc, ray_dir);
    let c = dot(oc, oc) - radius * radius;
    let discriminant = b * b - c;
    if (discriminant <= 0.0) {
        discard;
    }
    let root = sqrt(discriminant);
    let t_start = max(-b - root, 0.0);
    let t_end = -b + root;
    if (t_end <= t_start) {
        discard;
    }

    let heat = fire.heat_density_emission_turbulence.x;
    let density_scale = fire.heat_density_emission_turbulence.y;
    let emission = fire.heat_density_emission_turbulence.z;
    let turbulence = fire.heat_density_emission_turbulence.w;
    let wind = fire.wind_pad.xyz;
    let step_length = (t_end - t_start) / 48.0;
    var transmittance = 1.0;
    var radiance = vec3<f32>(0.0);
    var first_depth = 1.0;

    for (var i = 0u; i < 48u; i = i + 1u) {
        let t = t_start + (f32(i) + 0.5) * step_length;
        let world_pos = ray_origin + ray_dir * t;
        let local = (world_pos - center) / radius;
        let height = local.y * 0.5 + 0.5;
        let time = cam.position_time.w;
        let flow = wind * time;
        let wobble = sin(local.x * 11.0 + local.y * 8.0 + time * 2.4)
            * cos(local.z * 9.0 - time * 1.7);
        let noise = hash_noise(local * (8.0 + turbulence * 3.0) + flow * 2.0 + vec3<f32>(time * 0.35));
        let radial = length(local.xz);
        let plume_radius = mix(0.12, 0.58, clamp(height, 0.0, 1.0))
            + (noise - 0.5) * 0.18 * turbulence + wobble * 0.025;
        let body = 1.0 - smoothstep(plume_radius, plume_radius + 0.16, radial);
        let vertical = smoothstep(0.0, 0.12, height) * (1.0 - smoothstep(0.72, 1.0, height));
        let flame_density = max(body * vertical * (0.65 + noise * 0.7), 0.0) * density_scale;
        let alpha = 1.0 - exp(-flame_density * step_length * 2.4);
        let hot_color = mix(
            vec3<f32>(0.95, 0.055, 0.008),
            vec3<f32>(1.0, 0.72, 0.12),
            clamp(height * 1.8 * heat, 0.0, 1.0)
        );
        let core = 1.0 - smoothstep(0.0, 0.32, radial);
        let color = mix(hot_color, vec3<f32>(1.0, 0.96, 0.62), core * (1.0 - height) * 0.8);
        radiance += transmittance * alpha * color * emission;
        transmittance *= 1.0 - alpha;

        if (first_depth == 1.0 && alpha > 0.015) {
            let clip = cam.view_proj * vec4<f32>(world_pos, 1.0);
            first_depth = clamp(clip.z / clip.w, 0.0, 1.0);
        }
        if (transmittance < 0.015) {
            break;
        }
    }

    if (first_depth >= 1.0 || dot(radiance, vec3<f32>(0.333)) < 0.002) {
        discard;
    }
    var out: FsOut;
    out.color = vec4<f32>(radiance, 1.0 - transmittance);
    out.depth = first_depth;
    return out;
}
