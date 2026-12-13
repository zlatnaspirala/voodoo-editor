use crate::node::{GraphError, NodeGraph, NodeId, PinDef, PinDefault, PinType};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaderNodeKind {
    ConstFloat,
    ConstVec3,
    Time,
    WorldPos,
    WorldNormal,
    ViewDir,
    Fresnel,
    Sin,
    Cos,
    Add,
    Sub,
    Mul,
    Mix,
    Clamp,
    Smoothstep,
    TriplanarWave,
    VoronoiNoise,
    Uv,
    TextureSample,
    PbrOutput,
}

pub fn shader_node_catalog() -> &'static [ShaderNodeKind] {
    &[
        ShaderNodeKind::ConstFloat,
        ShaderNodeKind::ConstVec3,
        ShaderNodeKind::Time,
        ShaderNodeKind::WorldPos,
        ShaderNodeKind::WorldNormal,
        ShaderNodeKind::ViewDir,
        ShaderNodeKind::Fresnel,
        ShaderNodeKind::Sin,
        ShaderNodeKind::Cos,
        ShaderNodeKind::Add,
        ShaderNodeKind::Sub,
        ShaderNodeKind::Mul,
        ShaderNodeKind::Mix,
        ShaderNodeKind::Clamp,
        ShaderNodeKind::Smoothstep,
        ShaderNodeKind::TriplanarWave,
        ShaderNodeKind::VoronoiNoise,
        ShaderNodeKind::Uv,
        ShaderNodeKind::TextureSample,
        ShaderNodeKind::PbrOutput,
    ]
}

pub fn shader_node_spec(kind: ShaderNodeKind) -> (&'static str, Vec<PinDef>, Vec<PinDef>) {
    match kind {
        ShaderNodeKind::ConstFloat => (
            "Float",
            vec![PinDef::input("val", PinType::Float, PinDefault::Float(1.0))],
            vec![PinDef::output("out", PinType::Float)],
        ),
        ShaderNodeKind::ConstVec3 => (
            "Color / Vec3",
            vec![PinDef::input(
                "xyz",
                PinType::Vec3,
                PinDefault::Vec3([0.8, 0.85, 0.95]),
            )],
            vec![PinDef::output("out", PinType::Vec3)],
        ),
        ShaderNodeKind::Time => ("Time", vec![], vec![PinDef::output("t", PinType::Float)]),
        ShaderNodeKind::WorldPos => (
            "WorldPos",
            vec![],
            vec![PinDef::output("pos", PinType::Vec3)],
        ),
        ShaderNodeKind::WorldNormal => (
            "WorldNormal",
            vec![],
            vec![PinDef::output("normal", PinType::Vec3)],
        ),
        ShaderNodeKind::ViewDir => (
            "ViewDir",
            vec![],
            vec![PinDef::output("view", PinType::Vec3)],
        ),
        ShaderNodeKind::Fresnel => (
            "Fresnel Rim",
            vec![PinDef::input("power", PinType::Float, PinDefault::Float(4.0))],
            vec![PinDef::output("rim", PinType::Float)],
        ),
        ShaderNodeKind::Sin => (
            "Sin",
            vec![PinDef::input("x", PinType::Float, PinDefault::Float(0.0))],
            vec![PinDef::output("out", PinType::Float)],
        ),
        ShaderNodeKind::Cos => (
            "Cos",
            vec![PinDef::input("x", PinType::Float, PinDefault::Float(0.0))],
            vec![PinDef::output("out", PinType::Float)],
        ),
        ShaderNodeKind::Add => (
            "Add Vec3",
            vec![
                PinDef::input("a", PinType::Vec3, PinDefault::Vec3([0.0, 0.0, 0.0])),
                PinDef::input("b", PinType::Vec3, PinDefault::Vec3([0.0, 0.0, 0.0])),
            ],
            vec![PinDef::output("out", PinType::Vec3)],
        ),
        ShaderNodeKind::Sub => (
            "Sub Vec3",
            vec![
                PinDef::input("a", PinType::Vec3, PinDefault::Vec3([1.0, 1.0, 1.0])),
                PinDef::input("b", PinType::Vec3, PinDefault::Vec3([0.0, 0.0, 0.0])),
            ],
            vec![PinDef::output("out", PinType::Vec3)],
        ),
        ShaderNodeKind::Mul => (
            "Mul Vec3",
            vec![
                PinDef::input("a", PinType::Vec3, PinDefault::Vec3([1.0, 1.0, 1.0])),
                PinDef::input("b", PinType::Vec3, PinDefault::Vec3([1.0, 1.0, 1.0])),
            ],
            vec![PinDef::output("out", PinType::Vec3)],
        ),
        ShaderNodeKind::Mix => (
            "Mix Color",
            vec![
                PinDef::input("a", PinType::Vec3, PinDefault::Vec3([0.08, 0.22, 0.42])),
                PinDef::input("b", PinType::Vec3, PinDefault::Vec3([0.12, 0.85, 0.95])),
                PinDef::input("t", PinType::Float, PinDefault::Float(0.5)),
            ],
            vec![PinDef::output("out", PinType::Vec3)],
        ),
        ShaderNodeKind::Clamp => (
            "Clamp",
            vec![
                PinDef::input("x", PinType::Float, PinDefault::Float(0.5)),
                PinDef::input("min", PinType::Float, PinDefault::Float(0.0)),
                PinDef::input("max", PinType::Float, PinDefault::Float(1.0)),
            ],
            vec![PinDef::output("out", PinType::Float)],
        ),
        ShaderNodeKind::Smoothstep => (
            "Smoothstep",
            vec![
                PinDef::input("edge0", PinType::Float, PinDefault::Float(0.2)),
                PinDef::input("edge1", PinType::Float, PinDefault::Float(0.8)),
                PinDef::input("x", PinType::Float, PinDefault::Float(0.5)),
            ],
            vec![PinDef::output("out", PinType::Float)],
        ),
        ShaderNodeKind::TriplanarWave => (
            "Triplanar Wave",
            vec![
                PinDef::input("pos", PinType::Vec3, PinDefault::Vec3([0.0, 0.0, 0.0])),
                PinDef::input("time", PinType::Float, PinDefault::Float(0.0)),
                PinDef::input("scale", PinType::Float, PinDefault::Float(2.2)),
            ],
            vec![PinDef::output("factor", PinType::Float)],
        ),
        ShaderNodeKind::VoronoiNoise => (
            "Procedural Cellular",
            vec![
                PinDef::input("pos", PinType::Vec3, PinDefault::Vec3([0.0, 0.0, 0.0])),
                PinDef::input("scale", PinType::Float, PinDefault::Float(4.0)),
            ],
            vec![PinDef::output("cell", PinType::Float)],
        ),
        ShaderNodeKind::Uv => (
            "UV",
            vec![],
            vec![PinDef::output("uv", PinType::Vec2)],
        ),
        ShaderNodeKind::TextureSample => (
            "Texture Sample",
            vec![
                PinDef::input("texture", PinType::String, PinDefault::String(String::new())),
                PinDef::input("uv", PinType::Vec2, PinDefault::Vec2([0.0, 0.0])),
            ],
            vec![PinDef::output("color", PinType::Vec3)],
        ),
        ShaderNodeKind::PbrOutput => (
            "PBR Surface Output",
            vec![
                PinDef::input("albedo", PinType::Vec3, PinDefault::Vec3([0.8, 0.8, 0.8])),
                PinDef::input("roughness", PinType::Float, PinDefault::Float(0.22)),
                PinDef::input("emissive", PinType::Float, PinDefault::Float(0.15)),
                PinDef::input("metallic", PinType::Float, PinDefault::Float(0.0)),
            ],
            vec![],
        ),
    }
}

pub fn add_shader_node(
    graph: &mut NodeGraph<ShaderNodeKind>,
    kind: ShaderNodeKind,
    pos: [f32; 2],
) -> NodeId {
    let (title, inputs, outputs) = shader_node_spec(kind);
    graph.add_node(title, kind, pos, inputs, outputs)
}

pub fn demo_shader_graph() -> NodeGraph<ShaderNodeKind> {
    let mut g = NodeGraph::new();
    let time = add_shader_node(&mut g, ShaderNodeKind::Time, [30.0, 30.0]);
    let wpos = add_shader_node(&mut g, ShaderNodeKind::WorldPos, [30.0, 120.0]);
    let wave = add_shader_node(&mut g, ShaderNodeKind::TriplanarWave, [240.0, 70.0]);
    let mix = add_shader_node(&mut g, ShaderNodeKind::Mix, [470.0, 120.0]);
    let fresnel = add_shader_node(&mut g, ShaderNodeKind::Fresnel, [470.0, 20.0]);
    let out = add_shader_node(&mut g, ShaderNodeKind::PbrOutput, [710.0, 90.0]);

    let _ = g.connect(wpos, 0, wave, 0);
    let _ = g.connect(time, 0, wave, 1);
    let _ = g.connect(wave, 0, mix, 2);
    let _ = g.connect(mix, 0, out, 0);
    let _ = g.connect(fresnel, 0, out, 2);
    // Note: mix.a, mix.b, wave.scale, fresnel.power, and out.roughness intentionally stay
    // unconnected to demonstrate editable per-pin default values in the canvas!
    g
}

/// Minimal material graph used when an asset has no saved shader graph.
pub fn default_material_shader_graph() -> NodeGraph<ShaderNodeKind> {
    let mut graph = NodeGraph::new();
    let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [420.0, 120.0]);
    if let Some(node) = graph.node_mut(output) {
        if let Some(pin) = node.inputs.get_mut(2) {
            pin.default_value = PinDefault::Float(0.0);
        }
    }
    graph
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderTextureBinding {
    pub node_id: NodeId,
    pub asset_path: String,
    pub texture_binding: u32,
    pub sampler_binding: u32,
}

/// Returns all nodes that contribute to a PBR output. Unconnected editor nodes
/// must not generate shader code or resource bindings.
fn shader_graph_required_nodes(graph: &NodeGraph<ShaderNodeKind>) -> HashSet<NodeId> {
    let mut required = HashSet::new();
    let mut pending: Vec<NodeId> = graph.nodes.iter()
        .filter(|node| matches!(node.kind, ShaderNodeKind::PbrOutput))
        .map(|node| node.id)
        .collect();

    while let Some(id) = pending.pop() {
        if !required.insert(id) {
            continue;
        }
        pending.extend(
            graph.edges.iter()
                .filter(|edge| edge.to_node == id)
                .map(|edge| edge.from_node),
        );
    }
    required
}

/// Returns the stable texture/sampler binding layout used by the WGSL compiler.
pub fn shader_graph_texture_bindings(graph: &NodeGraph<ShaderNodeKind>) -> Vec<ShaderTextureBinding> {
    let required = shader_graph_required_nodes(graph);
    graph.nodes.iter()
        .filter(|node| required.contains(&node.id) && matches!(node.kind, ShaderNodeKind::TextureSample))
        .enumerate()
        .map(|(index, node)| {
            let asset_path = node.inputs.first().and_then(|pin| match &pin.default_value {
                PinDefault::String(path) => Some(path.clone()),
                _ => None,
            }).unwrap_or_default();
            let texture_binding = index as u32 * 2;
            ShaderTextureBinding {
                node_id: node.id,
                asset_path,
                texture_binding,
                sampler_binding: texture_binding + 1,
            }
        })
        .collect()
}

pub fn compile_shader_graph_wgsl(graph: &NodeGraph<ShaderNodeKind>) -> Result<String, GraphError> {
    let required = shader_graph_required_nodes(graph);
    if required.is_empty() {
        return Err(GraphError::MissingOutputNode);
    }
    let order = graph.topological_order()?;

    let mut exprs: HashMap<NodeId, String> = HashMap::new();
    let mut body = String::new();
    let mut texture_binding_declarations = String::new();
    for binding in shader_graph_texture_bindings(graph) {
        let _ = writeln!(texture_binding_declarations, "@group(1) @binding({}) var tex_{}: texture_2d<f32>;", binding.texture_binding, binding.node_id);
        let _ = writeln!(texture_binding_declarations, "@group(1) @binding({}) var samp_{}: sampler;", binding.sampler_binding, binding.node_id);
    }

    for id in order {
        if !required.contains(&id) {
            continue;
        }
        let node = graph.node(id).ok_or(GraphError::MissingNode(id))?;
        let var = format!("v_{id}");

        let resolve = |pin_idx: usize| -> String {
            if let Some(edge) = graph.input_source(id, pin_idx) {
                if let Some(upstream) = exprs.get(&edge.from_node) {
                    return upstream.clone();
                }
            }
            node.inputs
                .get(pin_idx)
                .map(|p| p.default_value.to_wgsl_literal(p.ty))
                .unwrap_or_else(|| "0.0".to_string())
        };

        match node.kind {
            ShaderNodeKind::ConstFloat => {
                let v = resolve(0);
                let _ = writeln!(body, "    let {var}: f32 = {v};");
                exprs.insert(id, var);
            }
            ShaderNodeKind::ConstVec3 => {
                let v = resolve(0);
                let _ = writeln!(body, "    let {var}: vec3<f32> = {v};");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Time => {
                let _ = writeln!(body, "    let {var}: f32 = in_time;");
                exprs.insert(id, var);
            }
            ShaderNodeKind::WorldPos => {
                let _ = writeln!(body, "    let {var}: vec3<f32> = in_world_pos;");
                exprs.insert(id, var);
            }
            ShaderNodeKind::WorldNormal => {
                let _ = writeln!(body, "    let {var}: vec3<f32> = normalize(in_world_normal);");
                exprs.insert(id, var);
            }
            ShaderNodeKind::ViewDir => {
                let _ = writeln!(body, "    let {var}: vec3<f32> = normalize(in_view_dir);");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Fresnel => {
                let p = resolve(0);
                let _ = writeln!(
                    body,
                    "    let {var}: f32 = pow(clamp(1.0 - max(dot(normalize(in_world_normal), normalize(in_view_dir)), 0.0), 0.0, 1.0), max({p}, 0.05));"
                );
                exprs.insert(id, var);
            }
            ShaderNodeKind::Sin => {
                let x = resolve(0);
                let _ = writeln!(body, "    let {var}: f32 = sin({x});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Cos => {
                let x = resolve(0);
                let _ = writeln!(body, "    let {var}: f32 = cos({x});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Add => {
                let a = resolve(0);
                let b = resolve(1);
                let _ = writeln!(body, "    let {var}: vec3<f32> = ({a} + {b});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Sub => {
                let a = resolve(0);
                let b = resolve(1);
                let _ = writeln!(body, "    let {var}: vec3<f32> = ({a} - {b});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Mul => {
                let a = resolve(0);
                let b = resolve(1);
                let _ = writeln!(body, "    let {var}: vec3<f32> = ({a} * {b});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Mix => {
                let a = resolve(0);
                let b = resolve(1);
                let t = resolve(2);
                let _ = writeln!(
                    body,
                    "    let {var}: vec3<f32> = mix({a}, {b}, clamp({t}, 0.0, 1.0));"
                );
                exprs.insert(id, var);
            }
            ShaderNodeKind::Clamp => {
                let x = resolve(0);
                let lo = resolve(1);
                let hi = resolve(2);
                let _ = writeln!(body, "    let {var}: f32 = clamp({x}, {lo}, {hi});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::Smoothstep => {
                let e0 = resolve(0);
                let e1 = resolve(1);
                let x = resolve(2);
                let _ = writeln!(body, "    let {var}: f32 = smoothstep({e0}, {e1}, {x});");
                exprs.insert(id, var);
            }
            ShaderNodeKind::TriplanarWave => {
                let p = resolve(0);
                let t = resolve(1);
                let s = resolve(2);
                let _ = writeln!(
                    body,
                    "    let {var}: f32 = 0.5 + 0.5 * sin({p}.x * {s} + {t} * 2.0) * cos({p}.z * {s} - {t} * 1.5);"
                );
                exprs.insert(id, var);
            }
            ShaderNodeKind::VoronoiNoise => {
                let p = resolve(0);
                let s = resolve(1);
                let _ = writeln!(
                    body,
                    "    let {var}: f32 = 0.5 + 0.5 * sin(length(fract({p} * {s}) - vec3<f32>(0.5)) * 6.28318);"
                );
                exprs.insert(id, var);
            }
            ShaderNodeKind::Uv => {
                let _ = writeln!(body, "    let {var}: vec2<f32> = in_uv;");
                exprs.insert(id, var);
            }
            ShaderNodeKind::TextureSample => {
                let uv = resolve(1);
                let _ = writeln!(body, "    let {var}: vec3<f32> = textureSample(tex_{id}, samp_{id}, {uv}).rgb;");
                exprs.insert(id, var);
            }
            ShaderNodeKind::PbrOutput => {
                let albedo = resolve(0);
                let rough = resolve(1);
                let emissive = resolve(2);
                let metallic = resolve(3);
                let _ = writeln!(
                    body,
                    "    return CustomSurface({albedo}, clamp({metallic}, 0.0, 1.0), clamp({rough}, 0.04, 1.0), vec3<f32>({emissive}) * {albedo});"
                );
            }
        }
    }

    Ok(format!(
        r#"struct CustomSurface {{
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    emissive: vec3<f32>,
}};

struct GraphUniforms {{
    cam_pos_time: vec4<f32>,
}};

@group(0) @binding(0) var<uniform> graph_u: GraphUniforms;
{texture_binding_declarations}
fn eval_custom_material(in_world_pos: vec3<f32>, in_world_normal: vec3<f32>, in_view_dir: vec3<f32>, in_uv: vec2<f32>, in_time: f32) -> CustomSurface {{
{body}}}

@fragment
fn fs_preview(@location(0) world_pos: vec3<f32>, @location(1) world_normal: vec3<f32>, @location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {{
    let v = normalize(graph_u.cam_pos_time.xyz - world_pos);
    let surf = eval_custom_material(world_pos, world_normal, v, uv, graph_u.cam_pos_time.w);
    return vec4<f32>(surf.albedo + surf.emissive, 1.0);
}}
"#
    ))
}


/// Resolved material surface produced by a graph that contains only constant/math nodes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticPbrSurface {
    pub albedo: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: f32,
}

#[derive(Debug, Clone, Copy)]
enum StaticShaderValue {
    Float(f32),
    Vec3([f32; 3]),
}

impl StaticShaderValue {
    fn as_float(self) -> Option<f32> {
        match self { Self::Float(value) => Some(value), _ => None }
    }

    fn as_vec3(self) -> Option<[f32; 3]> {
        match self { Self::Vec3(value) => Some(value), _ => None }
    }
}

fn static_default(pin: &PinDef) -> Option<StaticShaderValue> {
    match (&pin.default_value, pin.ty) {
        (PinDefault::Float(value), PinType::Float) => Some(StaticShaderValue::Float(*value)),
        (PinDefault::Vec3(value), PinType::Vec3) => Some(StaticShaderValue::Vec3(*value)),
        (_, PinType::Float) => Some(StaticShaderValue::Float(0.0)),
        (_, PinType::Vec3) => Some(StaticShaderValue::Vec3([0.0; 3])),
        _ => None,
    }
}

/// Evaluates constant and arithmetic material graphs on the CPU.
/// Dynamic inputs (world position, normals, time, view direction) are intentionally rejected;
/// those are handled by the future GPU graph execution path.
pub fn evaluate_static_pbr_graph(
    graph: &NodeGraph<ShaderNodeKind>,
) -> Result<StaticPbrSurface, String> {
    let output_ids: Vec<NodeId> = graph.nodes.iter()
        .filter(|node| matches!(node.kind, ShaderNodeKind::PbrOutput))
        .map(|node| node.id)
        .collect();
    if output_ids.is_empty() {
        return Err("Material graph has no PBR Surface Output".into());
    }
    let mut required = HashSet::new();
    let mut pending = output_ids;
    while let Some(id) = pending.pop() {
        if !required.insert(id) {
            continue;
        }
        for edge in graph.edges.iter().filter(|edge| edge.to_node == id) {
            pending.push(edge.from_node);
        }
    }

    let order = graph.topological_order().map_err(|error| error.to_string())?;
    let mut values: HashMap<NodeId, StaticShaderValue> = HashMap::new();
    let mut output = None;

    for id in order {
        if !required.contains(&id) {
            continue;
        }
        let node = graph.node(id).ok_or_else(|| format!("Missing shader node {id}"))?;
        let resolve = |pin_index: usize| -> Result<StaticShaderValue, String> {
            if let Some(edge) = graph.input_source(id, pin_index) {
                return values.get(&edge.from_node).copied()
                    .ok_or_else(|| format!("Node {} input {} has no evaluated source", id, pin_index));
            }
            node.inputs.get(pin_index)
                .and_then(static_default)
                .ok_or_else(|| format!("Node {} input {} has an unsupported default", id, pin_index))
        };
        let float = |pin_index: usize| -> Result<f32, String> {
            resolve(pin_index)?.as_float()
                .ok_or_else(|| format!("Node {} input {} expects Float", id, pin_index))
        };
        let vec3 = |pin_index: usize| -> Result<[f32; 3], String> {
            resolve(pin_index)?.as_vec3()
                .ok_or_else(|| format!("Node {} input {} expects Vec3", id, pin_index))
        };

        match node.kind {
            ShaderNodeKind::ConstFloat => { values.insert(id, StaticShaderValue::Float(float(0)?)); }
            ShaderNodeKind::ConstVec3 => { values.insert(id, StaticShaderValue::Vec3(vec3(0)?)); }
            ShaderNodeKind::Add => {
                let a = vec3(0)?; let b = vec3(1)?;
                values.insert(id, StaticShaderValue::Vec3([a[0]+b[0], a[1]+b[1], a[2]+b[2]]));
            }
            ShaderNodeKind::Sub => {
                let a = vec3(0)?; let b = vec3(1)?;
                values.insert(id, StaticShaderValue::Vec3([a[0]-b[0], a[1]-b[1], a[2]-b[2]]));
            }
            ShaderNodeKind::Mul => {
                let a = vec3(0)?; let b = vec3(1)?;
                values.insert(id, StaticShaderValue::Vec3([a[0]*b[0], a[1]*b[1], a[2]*b[2]]));
            }
            ShaderNodeKind::Mix => {
                let a = vec3(0)?; let b = vec3(1)?; let t = float(2)?.clamp(0.0, 1.0);
                values.insert(id, StaticShaderValue::Vec3([
                    a[0] + (b[0]-a[0])*t, a[1] + (b[1]-a[1])*t, a[2] + (b[2]-a[2])*t
                ]));
            }
            ShaderNodeKind::Clamp => {
                let x = float(0)?; let lo = float(1)?; let hi = float(2)?;
                values.insert(id, StaticShaderValue::Float(x.clamp(lo.min(hi), lo.max(hi))));
            }
            ShaderNodeKind::Smoothstep => {
                let e0 = float(0)?; let e1 = float(1)?; let x = float(2)?;
                let t = if (e1-e0).abs() < 1e-6 { 0.0 } else { ((x-e0)/(e1-e0)).clamp(0.0,1.0) };
                values.insert(id, StaticShaderValue::Float(t*t*(3.0-2.0*t)));
            }
            ShaderNodeKind::Sin => { values.insert(id, StaticShaderValue::Float(float(0)?.sin())); }
            ShaderNodeKind::Cos => { values.insert(id, StaticShaderValue::Float(float(0)?.cos())); }
            ShaderNodeKind::PbrOutput => {
                let albedo = vec3(0)?;
                let roughness = float(1)?.clamp(0.04, 1.0);
                let emissive = float(2)?.max(0.0);
                // Older serialized PbrOutput nodes have only three input pins.
                // Their missing metallic input retains the standard dielectric default.
                let metallic = if node.inputs.get(3).is_some()
                    || graph.input_source(id, 3).is_some()
                {
                    float(3)?.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                output = Some(StaticPbrSurface { albedo, metallic, roughness, emissive });
            }
            ShaderNodeKind::Time
            | ShaderNodeKind::WorldPos
            | ShaderNodeKind::WorldNormal
            | ShaderNodeKind::ViewDir
            | ShaderNodeKind::Fresnel
            | ShaderNodeKind::TriplanarWave
            | ShaderNodeKind::VoronoiNoise
            | ShaderNodeKind::Uv
            | ShaderNodeKind::TextureSample => {
                return Err(format!("{} requires GPU shader execution", node.title));
            }
        }
    }

    let surface = output.ok_or_else(|| "Material graph has no PBR Surface Output".to_string())?;
    if surface.albedo.iter().chain([surface.metallic, surface.roughness, surface.emissive].iter()).any(|v| !v.is_finite()) {
        return Err("Material graph produced a non-finite value".into());
    }
    Ok(surface)
}

#[cfg(test)]
mod static_material_graph_tests {
    use super::*;

    #[test]
    fn evaluates_constant_pbr_surface_and_math_nodes() {
        let mut graph = NodeGraph::new();
        let color_a = add_shader_node(&mut graph, ShaderNodeKind::ConstVec3, [0.0, 0.0]);
        let color_b = add_shader_node(&mut graph, ShaderNodeKind::ConstVec3, [0.0, 0.0]);
        let mix = add_shader_node(&mut graph, ShaderNodeKind::Mix, [0.0, 0.0]);
        let rough = add_shader_node(&mut graph, ShaderNodeKind::ConstFloat, [0.0, 0.0]);
        let metal = add_shader_node(&mut graph, ShaderNodeKind::ConstFloat, [0.0, 0.0]);
        let emissive = add_shader_node(&mut graph, ShaderNodeKind::ConstFloat, [0.0, 0.0]);
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [0.0, 0.0]);
        graph.node_mut(color_a).unwrap().inputs[0].default_value = PinDefault::Vec3([1.0, 0.0, 0.0]);
        graph.node_mut(color_b).unwrap().inputs[0].default_value = PinDefault::Vec3([0.0, 0.0, 1.0]);
        graph.node_mut(mix).unwrap().inputs[2].default_value = PinDefault::Float(0.25);
        graph.node_mut(rough).unwrap().inputs[0].default_value = PinDefault::Float(0.5);
        graph.node_mut(metal).unwrap().inputs[0].default_value = PinDefault::Float(0.8);
        graph.node_mut(emissive).unwrap().inputs[0].default_value = PinDefault::Float(0.2);
        graph.connect(color_a, 0, mix, 0).unwrap();
        graph.connect(color_b, 0, mix, 1).unwrap();
        graph.connect(mix, 0, output, 0).unwrap();
        graph.connect(rough, 0, output, 1).unwrap();
        graph.connect(emissive, 0, output, 2).unwrap();
        graph.connect(metal, 0, output, 3).unwrap();

        let surface = evaluate_static_pbr_graph(&graph).unwrap();
        assert_eq!(surface.albedo, [0.75, 0.0, 0.25]);
        assert_eq!(surface.metallic, 0.8);
        assert_eq!(surface.roughness, 0.5);
        assert_eq!(surface.emissive, 0.2);
    }

    #[test]
    fn legacy_pbr_output_without_metallic_pin_defaults_to_dielectric() {
        let mut graph = NodeGraph::new();
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [0.0, 0.0]);
        graph.node_mut(output).unwrap().inputs.pop();
        let surface = evaluate_static_pbr_graph(&graph).unwrap();
        assert_eq!(surface.metallic, 0.0);
    }

    #[test]
    fn ignores_unconnected_dynamic_nodes() {
        let mut graph = NodeGraph::new();
        add_shader_node(&mut graph, ShaderNodeKind::Time, [0.0, 0.0]);
        add_shader_node(&mut graph, ShaderNodeKind::WorldPos, [0.0, 0.0]);
        add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [0.0, 0.0]);
        let surface = evaluate_static_pbr_graph(&graph).unwrap();
        assert_eq!(surface.albedo, [0.8, 0.8, 0.8]);
    }

    #[test]
    fn default_material_graph_is_static_and_evaluable() {
        let graph = default_material_shader_graph();
        let surface = evaluate_static_pbr_graph(&graph).unwrap();
        assert_eq!(surface.albedo, [0.8, 0.8, 0.8]);
        assert_eq!(surface.emissive, 0.0);
    }


    #[test]
    fn texture_sample_node_has_asset_uv_and_color_pins() {
        let (title, inputs, outputs) = shader_node_spec(ShaderNodeKind::TextureSample);
        assert_eq!(title, "Texture Sample");
        assert_eq!(inputs[0].name, "texture");
        assert_eq!(inputs[0].ty, PinType::String);
        assert_eq!(inputs[1].name, "uv");
        assert_eq!(inputs[1].ty, PinType::Vec2);
        assert_eq!(outputs[0].name, "color");
        assert_eq!(outputs[0].ty, PinType::Vec3);
    }

    #[test]
    fn texture_sample_compiles_uv_and_texture_sampler_bindings() {
        let mut graph = NodeGraph::new();
        let uv = add_shader_node(&mut graph, ShaderNodeKind::Uv, [0.0, 0.0]);
        let sample = add_shader_node(&mut graph, ShaderNodeKind::TextureSample, [180.0, 0.0]);
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [420.0, 0.0]);
        graph.node_mut(sample).unwrap().inputs[0].default_value =
            PinDefault::String("textures/albedo.png".into());
        graph.connect(uv, 0, sample, 1).unwrap();
        graph.connect(sample, 0, output, 0).unwrap();

        let wgsl = compile_shader_graph_wgsl(&graph).unwrap();
        assert!(wgsl.contains("@group(1) @binding(0) var tex_2: texture_2d<f32>;"));
        assert!(wgsl.contains("@group(1) @binding(1) var samp_2: sampler;"));
        assert!(wgsl.contains("let v_1: vec2<f32> = in_uv;"));
        assert!(wgsl.contains("textureSample(tex_2, samp_2, v_1).rgb"));
        assert!(wgsl.contains("in_uv: vec2<f32>"));
        let bindings = shader_graph_texture_bindings(&graph);
        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].node_id, sample);
        assert_eq!(bindings[0].asset_path, "textures/albedo.png");
        assert_eq!(bindings[0].texture_binding, 0);
        assert_eq!(bindings[0].sampler_binding, 1);
    }

    #[test]
    fn disconnected_texture_sample_is_excluded_from_shader_and_bindings() {
        let mut graph = NodeGraph::new();
        let sample = add_shader_node(&mut graph, ShaderNodeKind::TextureSample, [0.0, 0.0]);
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [420.0, 0.0]);
        graph.node_mut(sample).unwrap().inputs[0].default_value =
            PinDefault::String("textures/disconnected.png".into());

        let wgsl = compile_shader_graph_wgsl(&graph).unwrap();
        assert!(!wgsl.contains("textureSample("));
        assert!(!wgsl.contains("tex_"));
        assert!(!wgsl.contains("samp_"));
        assert!(wgsl.contains("return CustomSurface(vec3<f32>(0.800000, 0.800000, 0.800000)"));
        assert!(shader_graph_texture_bindings(&graph).is_empty());
        assert!(graph.node(output).is_some());
    }

    #[test]
    fn rejects_dynamic_nodes_until_gpu_graph_execution_exists() {
        let mut graph = NodeGraph::new();
        let time = add_shader_node(&mut graph, ShaderNodeKind::Time, [0.0, 0.0]);
        let output = add_shader_node(&mut graph, ShaderNodeKind::PbrOutput, [0.0, 0.0]);
        // The static evaluator should reject dynamic nodes only when they actually
        // contribute to the material output. Disconnected editor nodes are ignored.
        graph.connect(time, 0, output, 2).unwrap();
        assert!(evaluate_static_pbr_graph(&graph).unwrap_err().contains("GPU shader execution"));
    }
}
