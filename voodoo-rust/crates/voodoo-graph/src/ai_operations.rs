//! Abstract task operations and deterministic local lowering into VM-node plans.
//!
//! The model describes intent using stable operation names. This module resolves those
//! operations against the engine-owned VM catalog and emits a typed lowering plan;
//! it does not call an AI provider or mutate an editor graph.

use crate::ai_catalog::CatalogSelection;
use crate::script_compiler::ScriptNodeKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// JSON-compatible values accepted in an abstract action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum AbstractValue {
    String(String),
    Number(f64),
    Boolean(bool),
    Vec3([f32; 3]),
}

/// One model-produced abstract action. IDs let later actions refer to earlier outputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbstractAction {
    pub id: String,
    pub operation: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub arguments: BTreeMap<String, AbstractValue>,
}

/// Public description of an abstract operation, including the capability IDs required
/// from the selected engine catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationDescriptor {
    pub id: String,
    pub description: String,
    pub aliases: Vec<String>,
    pub required_nodes: Vec<String>,
}

/// A reference to an output produced by another abstract action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputReference {
    pub action_id: String,
    pub output_pin: String,
}

/// Value assigned to a VM node input during lowering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", content = "value", rename_all = "snake_case")]
pub enum InputBinding {
    Literal(AbstractValue),
    Output(OutputReference),
}

/// One deterministic VM node placement and its input bindings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoweredNode {
    pub id: String,
    pub node_id: String,
    pub inputs: BTreeMap<String, InputBinding>,
    /// Previous lowered node whose exec output should feed this node's exec input.
    pub exec_after: Option<String>,
}

/// Result of lowering one abstract action. Nodes are ordered in execution order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoweredOperation {
    pub action_id: String,
    pub operation: String,
    pub nodes: Vec<LoweredNode>,
    pub output_aliases: BTreeMap<String, String>,
}

/// Errors are explicit and suitable for concise feedback to an AI repair attempt.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OperationError {
    #[error("unknown abstract operation '{0}'")]
    UnknownOperation(String),
    #[error("action id must not be empty")]
    EmptyActionId,
    #[error("action '{action_id}' is missing required argument '{argument}'")]
    MissingArgument { action_id: String, argument: String },
    #[error("action '{action_id}' has invalid value for '{argument}': expected {expected}")]
    InvalidArgument { action_id: String, argument: String, expected: String },
    #[error("action '{action_id}' is missing a target entity reference")]
    MissingTarget { action_id: String },
    #[error("action '{action_id}' requires target action '{target}', but it is not available")]
    UnknownTarget { action_id: String, target: String },
    #[error("selected catalog does not include required VM node '{0}'")]
    MissingCapability(String),
}

/// Registry of supported abstract operations. Handlers are deterministic local code.
#[derive(Debug, Clone, Default)]
pub struct OperationRegistry {
    descriptors: Vec<OperationDescriptor>,
}

impl OperationRegistry {
    pub fn built_in() -> Self {
        Self {
            descriptors: vec![
                descriptor(
                    "create_entity",
                    "Create a primitive or mesh entity in the scene.",
                    &["create", "add", "spawn", "make", "cube", "sphere"],
                    &[ScriptNodeKind::AddMesh],
                ),
                descriptor(
                    "apply_impulse",
                    "Apply a physics impulse to an existing entity. A convex-hull body is added first.",
                    &["push", "shove", "impulse", "force", "launch", "throw"],
                    &[ScriptNodeKind::AddConvexHullCollider, ScriptNodeKind::ApplyImpulse],
                ),
                descriptor(
                    "set_position",
                    "Set an existing entity's world position.",
                    &["place", "position", "teleport", "move_to"],
                    &[ScriptNodeKind::SetPosition],
                ),
                descriptor(
                    "translate_entity",
                    "Move an existing entity by a position delta.",
                    &["translate", "move_by", "offset"],
                    &[ScriptNodeKind::TranslateEntity],
                ),
            ],
        }
    }

    pub fn descriptors(&self) -> &[OperationDescriptor] {
        &self.descriptors
    }

    pub fn descriptor(&self, id: &str) -> Option<&OperationDescriptor> {
        self.descriptors.iter().find(|item| item.id == id)
    }

    /// Return only operations that can be implemented with the currently selected
    /// engine capabilities. This is the compact operation contract to send to a model.
    pub fn available_for_catalog<'a>(
        &'a self,
        catalog: &CatalogSelection,
    ) -> Vec<&'a OperationDescriptor> {
        self.descriptors
            .iter()
            .filter(|operation| {
                operation.required_nodes.iter().all(|required| {
                    catalog.nodes.iter().any(|node| node.id == *required)
                })
            })
            .collect()
    }

    /// Lower an abstract action only when every required node is present in the
    /// capability context selected by the engine for this request.
    pub fn lower(
        &self,
        action: &AbstractAction,
        catalog: &CatalogSelection,
        known_action_ids: &BTreeSet<String>,
    ) -> Result<LoweredOperation, OperationError> {
        if action.id.trim().is_empty() {
            return Err(OperationError::EmptyActionId);
        }
        let descriptor = self.descriptor(&action.operation)
            .ok_or_else(|| OperationError::UnknownOperation(action.operation.clone()))?;

        for required in &descriptor.required_nodes {
            if !catalog.nodes.iter().any(|node| node.id == *required) {
                return Err(OperationError::MissingCapability(required.clone()));
            }
        }

        match action.operation.as_str() {
            "create_entity" => lower_create_entity(action),
            "apply_impulse" => lower_apply_impulse(action, known_action_ids),
            "set_position" => lower_single_target_action(
                action,
                known_action_ids,
                ScriptNodeKind::SetPosition,
                "pos",
                "position",
            ),
            "translate_entity" => lower_single_target_action(
                action,
                known_action_ids,
                ScriptNodeKind::TranslateEntity,
                "delta",
                "delta",
            ),
            _ => Err(OperationError::UnknownOperation(action.operation.clone())),
        }
    }
}

fn descriptor(
    id: &str,
    description: &str,
    aliases: &[&str],
    kinds: &[ScriptNodeKind],
) -> OperationDescriptor {
    OperationDescriptor {
        id: id.to_owned(),
        description: description.to_owned(),
        aliases: aliases.iter().map(|value| (*value).to_owned()).collect(),
        required_nodes: kinds.iter().map(|kind| node_id(*kind)).collect(),
    }
}

fn node_id(kind: ScriptNodeKind) -> String {
    serde_json::to_string(&kind).unwrap_or_else(|_| format!("{kind:?}"))
}

fn lower_create_entity(action: &AbstractAction) -> Result<LoweredOperation, OperationError> {
    let primitive = match action.arguments.get("entity") {
        Some(AbstractValue::String(value)) => value.clone(),
        None => "cube".to_owned(),
        _ => return Err(invalid(action, "entity", "a string primitive or asset name")),
    };
    let mut inputs = BTreeMap::new();
    inputs.insert("name".into(), InputBinding::Literal(AbstractValue::String(action.id.clone())));
    inputs.insert("source".into(), InputBinding::Literal(AbstractValue::String(primitive)));
    if let Some(value) = action.arguments.get("position") {
        expect_vec3(action, "position", value)?;
        inputs.insert("pos".into(), InputBinding::Literal(value.clone()));
    }
    if let Some(value) = action.arguments.get("scale") {
        expect_vec3(action, "scale", value)?;
        inputs.insert("scale".into(), InputBinding::Literal(value.clone()));
    }

    let node = LoweredNode {
        id: format!("{}:spawn", action.id),
        node_id: node_id(ScriptNodeKind::AddMesh),
        inputs,
        exec_after: None,
    };
    Ok(LoweredOperation {
        action_id: action.id.clone(),
        operation: action.operation.clone(),
        nodes: vec![node],
        output_aliases: BTreeMap::from([("entity".into(), "slot".into())]),
    })
}

fn lower_apply_impulse(
    action: &AbstractAction,
    known_action_ids: &BTreeSet<String>,
) -> Result<LoweredOperation, OperationError> {
    let target = require_target(action, known_action_ids)?;
    let impulse = action.arguments.get("impulse")
        .ok_or_else(|| missing(action, "impulse"))?;
    expect_vec3(action, "impulse", impulse)?;

    let slot = InputBinding::Output(OutputReference {
        action_id: target.clone(),
        output_pin: "slot".into(),
    });
    let collider = LoweredNode {
        id: format!("{}:body", action.id),
        node_id: node_id(ScriptNodeKind::AddConvexHullCollider),
        inputs: BTreeMap::from([("slot".into(), slot.clone())]),
        exec_after: Some(format!("{target}:spawn")),
    };
    let apply = LoweredNode {
        id: format!("{}:impulse", action.id),
        node_id: node_id(ScriptNodeKind::ApplyImpulse),
        inputs: BTreeMap::from([
            ("slot".into(), slot),
            ("impulse".into(), InputBinding::Literal(impulse.clone())),
        ]),
        exec_after: Some(collider.id.clone()),
    };
    Ok(LoweredOperation {
        action_id: action.id.clone(),
        operation: action.operation.clone(),
        nodes: vec![collider, apply],
        output_aliases: BTreeMap::new(),
    })
}

fn lower_single_target_action(
    action: &AbstractAction,
    known_action_ids: &BTreeSet<String>,
    kind: ScriptNodeKind,
    pin: &str,
    argument: &str,
) -> Result<LoweredOperation, OperationError> {
    let target = require_target(action, known_action_ids)?;
    let value = action.arguments.get(argument).ok_or_else(|| missing(action, argument))?;
    expect_vec3(action, argument, value)?;
    let node = LoweredNode {
        id: format!("{}:action", action.id),
        node_id: node_id(kind),
        inputs: BTreeMap::from([
            ("slot".into(), InputBinding::Output(OutputReference {
                action_id: target.clone(),
                output_pin: "slot".into(),
            })),
            (pin.into(), InputBinding::Literal(value.clone())),
        ]),
        exec_after: Some(format!("{target}:spawn")),
    };
    Ok(LoweredOperation {
        action_id: action.id.clone(),
        operation: action.operation.clone(),
        nodes: vec![node],
        output_aliases: BTreeMap::new(),
    })
}

fn require_target(
    action: &AbstractAction,
    known_action_ids: &BTreeSet<String>,
) -> Result<String, OperationError> {
    let target = action.target.as_ref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| OperationError::MissingTarget { action_id: action.id.clone() })?;
    if !known_action_ids.contains(target) {
        return Err(OperationError::UnknownTarget {
            action_id: action.id.clone(),
            target: target.clone(),
        });
    }
    Ok(target.clone())
}

fn expect_vec3(
    action: &AbstractAction,
    argument: &str,
    value: &AbstractValue,
) -> Result<(), OperationError> {
    if matches!(value, AbstractValue::Vec3(_)) {
        Ok(())
    } else {
        Err(invalid(action, argument, "a three-dimensional vector"))
    }
}

fn missing(action: &AbstractAction, argument: &str) -> OperationError {
    OperationError::MissingArgument {
        action_id: action.id.clone(),
        argument: argument.to_owned(),
    }
}

fn invalid(action: &AbstractAction, argument: &str, expected: &str) -> OperationError {
    OperationError::InvalidArgument {
        action_id: action.id.clone(),
        argument: argument.to_owned(),
        expected: expected.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_catalog::{resolve_script_node_id, select_script_ai_nodes};

    fn action(id: &str, operation: &str) -> AbstractAction {
        AbstractAction {
            id: id.into(),
            operation: operation.into(),
            target: None,
            arguments: BTreeMap::new(),
        }
    }

    #[test]
    fn selected_catalog_exposes_only_supported_abstract_operations() {
        let registry = OperationRegistry::built_in();
        let catalog = select_script_ai_nodes("add cube and push it", 12);
        let available = registry.available_for_catalog(&catalog);
        let ids = available.iter().map(|item| item.id.as_str()).collect::<Vec<_>>();
        assert!(ids.contains(&"create_entity"));
        assert!(ids.contains(&"apply_impulse"));

        let narrow = select_script_ai_nodes("add cube", 8);
        let narrow_ids = registry.available_for_catalog(&narrow)
            .iter().map(|item| item.id.as_str()).collect::<Vec<_>>();
        assert!(narrow_ids.contains(&"create_entity"));
        assert!(!narrow_ids.contains(&"apply_impulse"));
    }

    #[test]
    fn create_cube_lowers_to_real_add_mesh_node() {
        let catalog = select_script_ai_nodes("add cube and push it", 12);
        let mut create = action("cube_1", "create_entity");
        create.arguments.insert("entity".into(), AbstractValue::String("cube".into()));
        let lowered = OperationRegistry::built_in()
            .lower(&create, &catalog, &BTreeSet::new())
            .unwrap();
        assert_eq!(lowered.nodes.len(), 1);
        assert_eq!(resolve_script_node_id(&lowered.nodes[0].node_id), Some(ScriptNodeKind::AddMesh));
        assert_eq!(lowered.nodes[0].inputs.get("source"), Some(&InputBinding::Literal(AbstractValue::String("cube".into()))));
        assert_eq!(lowered.output_aliases.get("entity").map(String::as_str), Some("slot"));
    }

    #[test]
    fn push_lowers_to_collider_then_impulse_using_target_slot() {
        let catalog = select_script_ai_nodes("add cube and push it", 12);
        let mut push = action("push_1", "apply_impulse");
        push.target = Some("cube_1".into());
        push.arguments.insert("impulse".into(), AbstractValue::Vec3([1.0, 0.0, 0.0]));
        let lowered = OperationRegistry::built_in()
            .lower(&push, &catalog, &BTreeSet::from(["cube_1".into()]))
            .unwrap();
        assert_eq!(lowered.nodes.len(), 2);
        assert_eq!(resolve_script_node_id(&lowered.nodes[0].node_id), Some(ScriptNodeKind::AddConvexHullCollider));
        assert_eq!(resolve_script_node_id(&lowered.nodes[1].node_id), Some(ScriptNodeKind::ApplyImpulse));
        assert_eq!(lowered.nodes[1].exec_after.as_deref(), Some("push_1:body"));
        assert_eq!(lowered.nodes[1].inputs.get("slot"), Some(&InputBinding::Output(OutputReference {
            action_id: "cube_1".into(), output_pin: "slot".into()
        })));
    }

    #[test]
    fn rejects_missing_capabilities_targets_and_typed_arguments() {
        let empty = CatalogSelection { query: String::new(), nodes: Vec::new() };
        let create = action("cube_1", "create_entity");
        assert!(matches!(
            OperationRegistry::built_in().lower(&create, &empty, &BTreeSet::new()),
            Err(OperationError::MissingCapability(_))
        ));

        let catalog = select_script_ai_nodes("add cube and push it", 12);
        let mut push = action("push_1", "apply_impulse");
        push.arguments.insert("impulse".into(), AbstractValue::Vec3([1.0, 0.0, 0.0]));
        assert!(matches!(
            OperationRegistry::built_in().lower(&push, &catalog, &BTreeSet::new()),
            Err(OperationError::MissingTarget { .. })
        ));

        push.target = Some("missing".into());
        assert!(matches!(
            OperationRegistry::built_in().lower(&push, &catalog, &BTreeSet::new()),
            Err(OperationError::UnknownTarget { .. })
        ));
    }
}
