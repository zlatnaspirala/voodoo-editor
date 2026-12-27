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

struct DrawParams {
    radius: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var<uniform> cam: CameraUniforms;
@group(0) @binding(1) var<storage, read> positions: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> draw: DrawParams;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) center_view: vec3<f32>,
    @location(1) corner: vec2<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) instance_index: u32,
) -> VsOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0)
    );
    let corner = corners[vertex_index];
    let center_view = (cam.view * vec4<f32>(positions[instance_index].xyz, 1.0)).xyz;
    let view_pos = center_view + vec3<f32>(corner * draw.radius, 0.0);
    var out: VsOut;
    out.clip_pos = cam.proj * vec4<f32>(view_pos, 1.0);
    out.center_view = center_view;
    out.corner = corner;
    return out;
}

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_main(in: VsOut) -> FsOut {
    let r2 = dot(in.corner, in.corner);
    if (r2 > 1.0) {
        discard;
    }
    let sphere_z = sqrt(max(1.0 - r2, 0.0));
    let view_pos = in.center_view + vec3<f32>(in.corner * draw.radius, -sphere_z * draw.radius);
    let clip = cam.proj * vec4<f32>(view_pos, 1.0);
    let normal = normalize(vec3<f32>(in.corner, -sphere_z));
    let light_dir = normalize(vec3<f32>(-0.35, 0.75, 0.55));
    let diffuse = max(dot(normal, light_dir), 0.0);
    let rim = pow(1.0 - sphere_z, 3.0);
    let base = vec3<f32>(0.08, 0.42, 0.78);
    let color = base * (0.28 + diffuse * 0.72) + vec3<f32>(0.08, 0.22, 0.32) * rim;
    var out: FsOut;
    out.color = vec4<f32>(color, 1.0);
    out.depth = clip.z / clip.w;
    return out;
}
