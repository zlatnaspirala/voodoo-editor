@group(0) @binding(0) var scene_hdr: texture_2d<f32>;
@group(0) @binding(1) var depth_tex: texture_depth_2d;
@group(0) @binding(2) var normal_rough_tex: texture_2d<f32>;
@group(0) @binding(3) var ssr_half: texture_2d<f32>;
@group(0) @binding(4) var output_hdr: texture_storage_2d<rgba16float, write>;

fn decode_normal(e: vec2<f32>) -> vec3<f32> {
    let f = e * 2.0 - 1.0;
    var n = vec3<f32>(f.x, f.y, 1.0 - abs(f.x) - abs(f.y));
    if (n.z < 0.0) {
        let sx = select(-1.0, 1.0, n.x >= 0.0);
        let sy = select(-1.0, 1.0, n.y >= 0.0);
        n = vec3<f32>((1.0 - abs(n.y)) * sx, (1.0 - abs(n.x)) * sy, n.z);
    }
    return normalize(n);
}

@compute @workgroup_size(8, 8, 1)
fn cs_ssr_upsample(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = textureDimensions(output_hdr);
    if (gid.x >= dims.x || gid.y >= dims.y) { return; }
    let coord = vec2<i32>(gid.xy);
    let hdr = textureLoad(scene_hdr, coord, 0).rgb;
    let depth = textureLoad(depth_tex, coord, 0);
    if (depth >= 0.9999) {
        textureStore(output_hdr, coord, vec4<f32>(hdr, 1.0));
        return;
    }

    let normal = decode_normal(textureLoad(normal_rough_tex, coord, 0).xy);
    let half_dims = textureDimensions(ssr_half);
    let half_pos = (vec2<f32>(gid.xy) + 0.5) * 0.5 - 0.5;
    let base = vec2<i32>(floor(half_pos));
    let frac = fract(half_pos);
    var refl_sum = vec3<f32>(0.0);
    var strength_sum = 0.0;
    var weight_sum = 0.0;

    for (var y = 0; y < 2; y = y + 1) {
        for (var x = 0; x < 2; x = x + 1) {
            let tap = clamp(base + vec2<i32>(x, y), vec2<i32>(0), vec2<i32>(half_dims) - 1);
            let sample = textureLoad(ssr_half, tap, 0);
            let sample_full = min(vec2<u32>(tap) * 2u + 1u, dims - vec2<u32>(1u));
            let sample_depth = textureLoad(depth_tex, vec2<i32>(sample_full), 0);
            let sample_normal = decode_normal(textureLoad(normal_rough_tex, vec2<i32>(sample_full), 0).xy);
            let wx = select(1.0 - frac.x, frac.x, x == 1);
            let wy = select(1.0 - frac.y, frac.y, y == 1);
            let spatial = max(wx * wy, 0.001);
            let depth_weight = exp(-abs(sample_depth - depth) * 120.0);
            let normal_weight = pow(max(dot(normal, sample_normal), 0.0), 16.0);
            let weight = spatial * depth_weight * normal_weight;
            refl_sum += sample.rgb * weight;
            strength_sum += sample.a * weight;
            weight_sum += weight;
        }
    }

    var reflected = vec3<f32>(0.0);
    var reflection_strength = 0.0;
    if (weight_sum > 1e-5) {
        reflected = refl_sum / weight_sum;
        reflection_strength = strength_sum / weight_sum;
    }
    textureStore(output_hdr, coord, vec4<f32>(hdr + reflected * reflection_strength * 0.5, 1.0));
}
