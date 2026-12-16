use serde::Serialize;
use voodoo_graph::{
    PinDefault, PinDef, ShaderNodeKind, script_node_catalog, script_node_category,
    script_node_spec, shader_node_catalog, shader_node_spec,
};

#[derive(Serialize)]
struct Pin {
    name: String,
    ty: String,
    #[serde(rename = "defaultVal")]
    default_val: String,
}

#[derive(Serialize)]
struct Node {
    graph: &'static str,
    category: String,
    kind: String,
    title: String,
    inputs: Vec<Pin>,
    outputs: Vec<OutputPin>,
}

#[derive(Serialize)]
struct OutputPin {
    name: String,
    ty: String,
}

fn default_text(value: &PinDefault) -> String {
    match value {
        PinDefault::None => "-".into(),
        PinDefault::Float(value) => value.to_string(),
        PinDefault::Vec2(value) => format!("[{}, {}]", value[0], value[1]),
        PinDefault::Vec3(value) => format!("[{}, {}, {}]", value[0], value[1], value[2]),
        PinDefault::Vec4(value) => {
            format!("[{}, {}, {}, {}]", value[0], value[1], value[2], value[3])
        }
        PinDefault::Bool(value) => value.to_string(),
        PinDefault::String(value) => format!("{value:?}"),
    }
}

fn inputs(pins: Vec<PinDef>) -> Vec<Pin> {
    pins.into_iter()
        .map(|pin| Pin {
            name: pin.name,
            ty: format!("{:?}", pin.ty),
            default_val: default_text(&pin.default_value),
        })
        .collect()
}

fn main() {
    let output = std::env::args().nth(1).expect("output TypeScript path required");
    let mut nodes = Vec::new();

    for &kind in script_node_catalog() {
        let (title, input_pins, output_pins) = script_node_spec(kind);
        nodes.push(Node {
            graph: "VisualScript",
            category: script_node_category(kind).label().into(),
            kind: format!("{kind:?}"),
            title: title.into(),
            inputs: inputs(input_pins),
            outputs: output_pins
                .into_iter()
                .map(|pin| OutputPin { name: pin.name, ty: format!("{:?}", pin.ty) })
                .collect(),
        });
    }

    for &kind in shader_node_catalog() {
        let (title, input_pins, output_pins) = shader_node_spec(kind);
        let category = match kind {
            ShaderNodeKind::ConstFloat | ShaderNodeKind::ConstVec3 => "Constants",
            ShaderNodeKind::Time
            | ShaderNodeKind::WorldPos
            | ShaderNodeKind::WorldNormal
            | ShaderNodeKind::ViewDir
            | ShaderNodeKind::Uv => "Input",
            ShaderNodeKind::Fresnel => "Lighting",
            ShaderNodeKind::Sin
            | ShaderNodeKind::Cos
            | ShaderNodeKind::Add
            | ShaderNodeKind::Sub
            | ShaderNodeKind::Mul
            | ShaderNodeKind::Clamp
            | ShaderNodeKind::Smoothstep => "Math",
            ShaderNodeKind::TriplanarWave | ShaderNodeKind::VoronoiNoise => "Pattern",
            ShaderNodeKind::Mix => "Blend",
            ShaderNodeKind::TextureSample => "Texture",
            ShaderNodeKind::PbrOutput => "Output",
        };
        nodes.push(Node {
            graph: "ShaderGraph",
            category: category.into(),
            kind: format!("{kind:?}"),
            title: title.into(),
            inputs: inputs(input_pins),
            outputs: output_pins
                .into_iter()
                .map(|pin| OutputPin { name: pin.name, ty: format!("{:?}", pin.ty) })
                .collect(),
        });
    }

    let json = serde_json::to_string_pretty(&nodes).expect("serialize node catalog");
    let source = format!(
        "import type {{ NodeCatalogEntry }} from './apiDocsData';\n\nexport const NODE_CATALOG: NodeCatalogEntry[] = {json};\n"
    );
    std::fs::write(output, source).expect("write generated node catalog");
}
