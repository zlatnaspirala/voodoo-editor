//! Atomic materialization of validated AI lowering plans into real VM node graphs.
//!
//! This module is deterministic and provider/editor independent. It builds a fresh graph,
//! applies literal pin defaults, resolves symbolic output references, connects execution
//! flow, and compiles the result before returning it to a caller.

use crate::ai_catalog::CatalogSelection;
use crate::ai_operations::{AbstractValue, InputBinding, LoweredOperation};
use crate::ai_validation::{AiValidationReport, validate_lowered_operations};
use crate::node::{NodeGraph, NodeId, PinDefault, PinDir, PinType};
use crate::script_bytecode::{CompiledProgram, EventKind};
use crate::script_compiler::{
    ScriptNodeKind, add_script_node, compile_visual_script, script_node_spec,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Result of materializing a complete AI plan. Node IDs are stable keys from the
/// lowering plan mapped to actual graph-local IDs.
#[derive(Debug, Clone)]
pub struct MaterializedAiGraph {
    pub graph: NodeGraph<ScriptNodeKind>,
    pub node_ids: BTreeMap<String, NodeId>,
    pub event_node: NodeId,
    pub compiled: CompiledProgram,
}

/// Errors prevent partially-built or uncompiled graphs from escaping this API.
#[derive(Debug, thiserror::Error)]
pub enum AiMaterializeError {
    #[error("AI plan validation failed")]
    InvalidPlan(AiValidationReport),
    #[error("could not connect generated VM graph: {0}")]
    Graph(String),
    #[error("generated VM graph did not compile: {0}")]
    Compile(String),
    #[error("lowered node '{node_id}' references missing node '{reference}'")]
    MissingReference { node_id: String, reference: String },
    #[error("lowered node '{node_id}' references unknown output pin '{pin}'")]
    MissingOutputPin { node_id: String, pin: String },
    #[error("lowered node '{node_id}' references unknown input pin '{pin}'")]
    MissingInputPin { node_id: String, pin: String },
    #[error("lowered node '{0}' has no execution output required by a dependent node")]
    MissingExecOutput(String),
    #[error("lowered node '{0}' has no execution input required by a dependency")]
    MissingExecInput(String),
}

/// Build a fresh OnStart-driven visual script from a validated plan.
///
/// Operations are materialized in their supplied order. Explicit exec_after dependencies
/// are honored; otherwise each operation's first node is chained after the previous
/// operation's terminal node. The caller's existing graph is never mutated.
pub fn materialize_ai_graph(
    operations: &[LoweredOperation],
    catalog: &CatalogSelection,
) -> Result<MaterializedAiGraph, AiMaterializeError> {
    let report = validate_lowered_operations(operations, catalog);
    if !report.is_valid() {
        return Err(AiMaterializeError::InvalidPlan(report));
    }

    let mut graph = NodeGraph::new();
    let event_node = add_script_node(
        &mut graph,
        ScriptNodeKind::Event(EventKind::OnStart),
        [24.0, 24.0],
    );
    let mut node_ids = BTreeMap::new();
    let mut node_positions = BTreeMap::new();
    let mut row = 0usize;

    // First pass: create every real VM node and apply literal values by pin name.
    for operation in operations {
        for lowered in &operation.nodes {
            let kind = crate::ai_catalog::resolve_script_node_id(&lowered.node_id)
                .ok_or_else(|| AiMaterializeError::MissingReference {
                    node_id: lowered.id.clone(),
                    reference: lowered.node_id.clone(),
                })?;
            let position = [300.0 + (row % 3) as f32 * 300.0, 24.0 + (row / 3) as f32 * 180.0];
            row += 1;
            let graph_id = add_script_node(&mut graph, kind, position);
            node_ids.insert(lowered.id.clone(), graph_id);
            node_positions.insert(lowered.id.clone(), graph_id);

            let node = graph.node_mut(graph_id).expect("newly-added node exists");
            for (pin_name, binding) in &lowered.inputs {
                let Some(pin_index) = node.inputs.iter().position(|pin| {
                    pin.name == *pin_name && pin.dir == PinDir::Input
                }) else {
                    return Err(AiMaterializeError::MissingInputPin {
                        node_id: lowered.id.clone(),
                        pin: pin_name.clone(),
                    });
                };
                if let InputBinding::Literal(value) = binding {
                    node.inputs[pin_index].default_value = to_pin_default(value)
                        .ok_or_else(|| AiMaterializeError::Compile(format!(
                            "literal for '{}' on node '{}' is not finite",
                            pin_name, lowered.id
                        )))?;
                }
            }
        }
    }

    // Second pass: connect value references and explicit execution dependencies.
    let mut terminal_node: Option<NodeId> = None;
    for operation in operations {
        for (node_index, lowered) in operation.nodes.iter().enumerate() {
            let target_id = *node_ids.get(&lowered.id).ok_or_else(|| {
                AiMaterializeError::MissingReference {
                    node_id: lowered.id.clone(),
                    reference: lowered.id.clone(),
                }
            })?;

            for (pin_name, binding) in &lowered.inputs {
                let InputBinding::Output(reference) = binding else { continue };
                let source_key = resolve_output_reference(operations, &reference.action_id, &reference.output_pin)
                    .ok_or_else(|| AiMaterializeError::MissingReference {
                        node_id: lowered.id.clone(),
                        reference: format!("{}:{}", reference.action_id, reference.output_pin),
                    })?;
                let source_id = *node_ids.get(&source_key).ok_or_else(|| {
                    AiMaterializeError::MissingReference {
                        node_id: lowered.id.clone(),
                        reference: source_key.clone(),
                    }
                })?;
                let source_node = graph.node(source_id).expect("source node was materialized");
                let source_pin = source_node.outputs.iter().position(|pin| {
                    pin.name == reference.output_pin && pin.dir == PinDir::Output
                }).ok_or_else(|| AiMaterializeError::MissingOutputPin {
                    node_id: lowered.id.clone(),
                    pin: reference.output_pin.clone(),
                })?;
                let target_node = graph.node(target_id).expect("target node was materialized");
                let target_pin = target_node.inputs.iter().position(|pin| {
                    pin.name == *pin_name && pin.dir == PinDir::Input
                }).ok_or_else(|| AiMaterializeError::MissingInputPin {
                    node_id: lowered.id.clone(),
                    pin: pin_name.clone(),
                })?;
                graph.connect(source_id, source_pin, target_id, target_pin)
                    .map_err(|error| AiMaterializeError::Graph(error.to_string()))?;
            }

            let dependency = if let Some(previous_key) = &lowered.exec_after {
                Some(*node_ids.get(previous_key).ok_or_else(|| {
                    AiMaterializeError::MissingReference {
                        node_id: lowered.id.clone(),
                        reference: previous_key.clone(),
                    }
                })?)
            } else if node_index == 0 {
                terminal_node.or(Some(event_node))
            } else {
                // Nodes inside a single operation without an explicit dependency are
                // also serialized in their declared order.
                terminal_node
            };

            if let Some(source_id) = dependency {
                connect_exec(&mut graph, source_id, target_id, &lowered.id)?;
            }

            if has_exec_output(&graph, target_id) {
                terminal_node = Some(target_id);
            }
        }
    }

    let compiled = compile_visual_script(&graph)
        .map_err(|error| AiMaterializeError::Compile(error.to_string()))?;

    Ok(MaterializedAiGraph {
        graph,
        node_ids,
        event_node,
        compiled,
    })
}

fn resolve_output_reference(
    operations: &[LoweredOperation],
    action_id: &str,
    output_pin: &str,
) -> Option<String> {
    let operation = operations.iter().find(|item| item.action_id == action_id)?;
    let alias_node = operation.nodes.first()?;
    let exported = operation.output_aliases.values().any(|pin| pin == output_pin);
    exported.then(|| alias_node.id.clone())
}

fn connect_exec(
    graph: &mut NodeGraph<ScriptNodeKind>,
    source_id: NodeId,
    target_id: NodeId,
    target_key: &str,
) -> Result<(), AiMaterializeError> {
    let source = graph.node(source_id).ok_or_else(|| AiMaterializeError::MissingReference {
        node_id: target_key.to_owned(),
        reference: format!("graph node {source_id}"),
    })?;
    let output = source.outputs.iter().position(|pin| pin.dir == PinDir::Output && pin.ty == PinType::Exec)
        .ok_or_else(|| AiMaterializeError::MissingExecOutput(target_key.to_owned()))?;
    let target = graph.node(target_id).ok_or_else(|| AiMaterializeError::MissingReference {
        node_id: target_key.to_owned(),
        reference: format!("graph node {target_id}"),
    })?;
    let input = target.inputs.iter().position(|pin| pin.dir == PinDir::Input && pin.ty == PinType::Exec)
        .ok_or_else(|| AiMaterializeError::MissingExecInput(target_key.to_owned()))?;
    graph.connect(source_id, output, target_id, input)
        .map_err(|error| AiMaterializeError::Graph(error.to_string()))
}

fn has_exec_output(graph: &NodeGraph<ScriptNodeKind>, node_id: NodeId) -> bool {
    graph.node(node_id).is_some_and(|node| {
        node.outputs.iter().any(|pin| pin.dir == PinDir::Output && pin.ty == PinType::Exec)
    })
}

fn to_pin_default(value: &AbstractValue) -> Option<PinDefault> {
    match value {
        AbstractValue::String(value) => Some(PinDefault::String(value.clone())),
        AbstractValue::Number(value) if value.is_finite() => Some(PinDefault::Float(*value as f32)),
        AbstractValue::Number(_) => None,
        AbstractValue::Boolean(value) => Some(PinDefault::Bool(*value)),
        AbstractValue::Vec3(value) if value.iter().all(|component| component.is_finite()) => {
            Some(PinDefault::Vec3(*value))
        }
        AbstractValue::Vec3(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_catalog::select_script_ai_nodes;
    use crate::ai_operations::{AbstractAction, AbstractValue, OperationRegistry};
    use crate::ai_validation::validate_abstract_actions;
    use std::collections::{BTreeMap, BTreeSet};

    fn action(id: &str, operation: &str) -> AbstractAction {
        AbstractAction { id: id.into(), operation: operation.into(), target: None, arguments: BTreeMap::new() }
    }

    fn lower(actions: &[AbstractAction], catalog: &CatalogSelection) -> Vec<LoweredOperation> {
        let registry = OperationRegistry::built_in();
        let mut known = BTreeSet::new();
        let mut lowered = Vec::new();
        for action in actions {
            lowered.push(registry.lower(action, catalog, &known).unwrap());
            if action.operation == "create_entity" { known.insert(action.id.clone()); }
        }
        lowered
    }

    #[test]
    fn materializes_cube_and_impulse_into_compilable_vm_graph() {
        let catalog = select_script_ai_nodes("add cube and push it", 12);
        let mut cube = action("cube", "create_entity");
        cube.arguments.insert("entity".into(), AbstractValue::String("cube".into()));
        cube.arguments.insert("position".into(), AbstractValue::Vec3([0.0, 2.0, 0.0]));
        let mut push = action("push", "apply_impulse");
        push.target = Some("cube".into());
        push.arguments.insert("impulse".into(), AbstractValue::Vec3([1.0, 0.0, 0.0]));
        let actions = vec![cube, push];
        assert!(validate_abstract_actions(&actions).is_valid());
        let operations = lower(&actions, &catalog);
        let result = materialize_ai_graph(&operations, &catalog).unwrap();
        assert_eq!(result.graph.nodes.len(), 4); // OnStart + mesh + collider + impulse
        assert_eq!(result.graph.edges.len(), 5); // 3 execution + 2 value edges
        assert!(result.graph.topological_order().is_ok());
    }

    #[test]
    fn invalid_plan_never_returns_a_partial_graph() {
        let catalog = select_script_ai_nodes("add cube", 12);
        let mut operation = lower(&[action("cube", "create_entity")], &catalog);
        operation[0].nodes[0].inputs.insert(
            "unknown".into(),
            InputBinding::Literal(AbstractValue::String("bad".into())),
        );
        assert!(matches!(
            materialize_ai_graph(&operation, &catalog),
            Err(AiMaterializeError::InvalidPlan(_))
        ));
    }

    #[test]
    fn materializer_uses_actual_pin_names_and_preserves_defaults() {
        let catalog = select_script_ai_nodes("add cube", 12);
        let mut cube = action("cube", "create_entity");
        cube.arguments.insert("position".into(), AbstractValue::Vec3([3.0, 4.0, 5.0]));
        let operations = lower(&[cube], &catalog);
        let result = materialize_ai_graph(&operations, &catalog).unwrap();
        let mesh_id = result.node_ids["cube:spawn"];
        let mesh = result.graph.node(mesh_id).unwrap();
        let pos = mesh.inputs.iter().find(|pin| pin.name == "pos").unwrap();
        assert_eq!(pos.default_value, PinDefault::Vec3([3.0, 4.0, 5.0]));
    }
}
