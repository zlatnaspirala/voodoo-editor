pub mod ai_catalog;
pub mod ai_materialize;
pub mod ai_operations;
pub mod ai_validation;
pub mod node;
pub mod script_bytecode;
pub mod script_compiler;
pub mod script_vm;

#[cfg(feature = "shader-authoring")]
pub mod shader_graph;
#[cfg(feature = "shader-authoring")]
pub mod wgsl_validate;

pub use ai_operations::{
    AbstractAction, AbstractValue, InputBinding, LoweredNode, LoweredOperation,
    OperationDescriptor, OperationError, OperationRegistry, OutputReference,
};
pub use ai_materialize::{AiMaterializeError, MaterializedAiGraph, materialize_ai_graph};
pub use ai_validation::{
    AiValidationIssue, AiValidationReport, MAX_AI_VALIDATION_ISSUES,
    validate_abstract_actions, validate_lowered_operations,
};
pub use ai_catalog::{
    CatalogNode, CatalogPin, CatalogSelection, resolve_script_node_id, script_ai_catalog,
    select_script_ai_nodes,
};
pub use node::{
    GraphEdge, GraphError, GraphNode, NodeGraph, NodeId, PinDef, PinDefault, PinDir, PinType,
};
pub use script_bytecode::{CompiledProgram, EventKind, OpCode, RuntimePlatform, Value};
pub use script_compiler::{
    ScriptNodeCategory, ScriptNodeKind, ScriptValue, ScriptVariable, ScriptVariableType,
    add_script_node, add_script_variable_nodes, compile_visual_script, compile_visual_script_with_variables,
    script_variable_pin,
    create_subscript_graph, demo_visual_script, script_node_catalog, script_node_category,
    script_node_spec,
};
pub use script_vm::{EngineScriptHost, ScriptVm};

#[cfg(feature = "shader-authoring")]
pub use shader_graph::{
    ShaderNodeKind, ShaderTextureBinding, StaticPbrSurface, add_shader_node, compile_shader_graph_wgsl,
    default_material_shader_graph, demo_shader_graph, evaluate_static_pbr_graph, shader_graph_texture_bindings,
    shader_node_catalog, shader_node_spec,
};
#[cfg(feature = "shader-authoring")]
pub use wgsl_validate::{WgslValidationReport, validate_wgsl};
