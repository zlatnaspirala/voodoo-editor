const INVALID: u32 = 0xffffffffu;
const PI: f32 = 3.141592653589793;

struct Params {
    counts: vec4<u32>, // live particles, cells, grid x, grid y
    grid: vec4<u32>,   // grid z, padding...
    params0: vec4<f32>, // dt, h, rest density, stiffness
    params1: vec4<f32>, // viscosity, particle mass, padding...
    gravity: vec4<f32>,
    bounds: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> positions_in: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> velocities_in: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> positions_out: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> velocities_out: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> density_pressure: array<vec2<f32>>;
@group(0) @binding(6) var<storage, read_write> cell_heads: array<atomic<u32>>;
@group(0) @binding(7) var<storage, read_write> next_particle: array<u32>;
@group(0) @binding(8) var<storage, read_write> forces: array<vec4<f32>>;

fn grid_dims() -> vec3<u32> {
    return vec3<u32>(params.counts.z, params.counts.w, params.grid.x);
}

fn cell_coord(position: vec3<f32>) -> vec3<u32> {
    let half_bounds = params.bounds.xyz * 0.5;
    let raw = floor((position + half_bounds) / params.params0.y);
    let max_cell = grid_dims() - vec3<u32>(1u);
    return min(vec3<u32>(max(raw, vec3<f32>(0.0))), max_cell);
}

fn cell_index(coord: vec3<u32>) -> u32 {
    let dims = grid_dims();
    return coord.x + dims.x * (coord.y + dims.y * coord.z);
}

@compute @workgroup_size(64)
fn clear_grid(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.counts.y) { return; }
    atomicStore(&cell_heads[gid.x], INVALID);
}

@compute @workgroup_size(64)
fn insert_particles(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.counts.x) { return; }
    let cell = cell_index(cell_coord(positions_in[i].xyz));
    let previous = atomicExchange(&cell_heads[cell], i);
    next_particle[i] = previous;
}

@compute @workgroup_size(64)
fn compute_density_pressure(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.counts.x) { return; }
    let h = params.params0.y;
    let h2 = h * h;
    let p = positions_in[i].xyz;
    let base = cell_coord(p);
    let dims = grid_dims();
    var density = 0.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let c = vec3<i32>(base) + vec3<i32>(x, y, z);
                if (any(c < vec3<i32>(0)) || any(c >= vec3<i32>(dims))) { continue; }
                var j = atomicLoad(&cell_heads[cell_index(vec3<u32>(c))]);
                var visits = 0u;
                loop {
                    if (j == INVALID || visits >= params.counts.x) { break; }
                    let r = p - positions_in[j].xyz;
                    let r2 = dot(r, r);
                    if (r2 < h2) {
                        let q = h2 - r2;
                        density += params.params1.y * (315.0 / (64.0 * PI * pow(h, 9.0))) * q * q * q;
                    }
                    j = next_particle[j];
                    visits += 1u;
                }
            }
        }
    }
    density = max(density, 0.0001);
    // Clamp tensile pressure to avoid unphysical attraction at the free surface.
    let pressure = max(params.params0.w * (density - params.params0.z), 0.0);
    density_pressure[i] = vec2<f32>(density, pressure);
}

@compute @workgroup_size(64)
fn compute_forces(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.counts.x) { return; }
    let h = params.params0.y;
    let p_i = positions_in[i].xyz;
    let v_i = velocities_in[i].xyz;
    let rho_i = max(density_pressure[i].x, 0.0001);
    let pressure_i = density_pressure[i].y;
    let base = cell_coord(p_i);
    let dims = grid_dims();
    var pressure_force = vec3<f32>(0.0);
    var viscosity_force = vec3<f32>(0.0);
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let c = vec3<i32>(base) + vec3<i32>(x, y, z);
                if (any(c < vec3<i32>(0)) || any(c >= vec3<i32>(dims))) { continue; }
                var j = atomicLoad(&cell_heads[cell_index(vec3<u32>(c))]);
                var visits = 0u;
                loop {
                    if (j == INVALID || visits >= params.counts.x) { break; }
                    if (j != i) {
                        let delta = p_i - positions_in[j].xyz;
                        let distance = length(delta);
                        if (distance > 0.00001 && distance < h) {
                            let rho_j = max(density_pressure[j].x, 0.0001);
                            let pressure_j = density_pressure[j].y;
                            let grad = -45.0 / (PI * pow(h, 6.0)) * pow(h - distance, 2.0);
                            let pressure_scale = pressure_i / (rho_i * rho_i) + pressure_j / (rho_j * rho_j);
                            // SPH pressure acceleration: -sum(m_j * pressure_term * grad W).
                            pressure_force += -params.params1.y * pressure_scale
                                * grad * (delta / distance);
                            let laplacian = 45.0 / (PI * pow(h, 6.0)) * (h - distance);
                            // Viscosity acceleration: sum(m_j * nu / rho_j * dv * laplacian W).
                            viscosity_force += params.params1.x * params.params1.y
                                * (velocities_in[j].xyz - v_i) / rho_j * laplacian;
                        }
                    }
                    j = next_particle[j];
                    visits += 1u;
                }
            }
        }
    }
    forces[i] = vec4<f32>(pressure_force + viscosity_force, 0.0);
}

@compute @workgroup_size(64)
fn integrate_particles(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.counts.x) { return; }
    let dt = params.params0.x;
    var p = positions_in[i].xyz;
    var v = velocities_in[i].xyz;
    let acceleration = forces[i].xyz + params.gravity.xyz;
    v += acceleration * dt;
    p += v * dt;

    let half_bounds = params.bounds.xyz * 0.5;
    let radius = bitcast<f32>(params.grid.y);
    for (var axis = 0u; axis < 3u; axis++) {
        let limit = max(half_bounds[axis] - radius, 0.001);
        if (p[axis] < -limit) {
            p[axis] = -limit;
            v[axis] = abs(v[axis]) * 0.35;
        } else if (p[axis] > limit) {
            p[axis] = limit;
            v[axis] = -abs(v[axis]) * 0.35;
        }
    }
    positions_out[i] = vec4<f32>(p, 1.0);
    velocities_out[i] = vec4<f32>(v, 0.0);
}
