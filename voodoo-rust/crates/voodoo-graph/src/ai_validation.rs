//! Deterministic validation for AI-authored abstract actions and lowered VM plans.
//!
//! Validation is engine-owned and provider-independent. It checks references, node
//! schemas, pin directions/types, execution ordering, and bounded repair diagnostics
//! before an editor is allowed to materialize a graph.

use crate::ai_catalog::{resolve_script_node_id, CatalogSelection};
use crate::ai_operations::{AbstractAction, AbstractValue, InputBinding, LoweredOperation};
use crate::node::{PinDefault, PinDir, PinType};
use crate::script_compiler::script_node_spec;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum diagnostics returned to a caller (and potentially sent back to a model).
pub const MAX_AI_VALIDATION_ISSUES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiValidationIssue {
    pub code: &'static str,
    pub message: String,
    pub action_id: Option<String>,
    pub node_id: Option<String>,
    pub pin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AiValidationReport {
    pub issues: Vec<AiValidationIssue>,
    pub truncated: bool,
}

impl AiValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }

    fn push(&mut self, issue: AiValidationIssue) {
        if self.issues.len() < MAX_AI_VALIDATION_ISSUES {
            self.issues.push(issue);
        } else {
            self.truncated = true;
        }
    }
}

fn issue(
    code: &'static str,
    message: impl Into<String>,
    action_id: Option<&str>,
    node_id: Option<&str>,
    pin: Option<&str>,
) -> AiValidationIssue {
    AiValidationIssue {
        code,
        message: message.into(),
        action_id: action_id.map(str::to_owned),
        node_id: node_id.map(str::to_owned),
        pin: pin.map(str::to_owned),
    }
}

/// Validate action IDs, operation availability, and entity-target references.
/// Target references must point to an earlier create_entity action.
pub fn validate_abstract_actions(actions: &[AbstractAction]) -> AiValidationReport {
    let mut report = AiValidationReport::default();
    let mut seen = BTreeSet::new();
    let mut created = BTreeSet::new();

    for action in actions {
        if action.id.trim().is_empty() {
            report.push(issue("empty_action_id", "Action id must not be empty.", None, None, None));
            continue;
        }
        if !seen.insert(action.id.clone()) {
            report.push(issue("duplicate_action_id", format!("Action id '{}' is duplicated.", action.id), Some(&action.id), None, None));
            continue;
        }
        match action.operation.as_str() {
            "create_entity" => {
                if action.target.as_ref().is_some_and(|target| !target.trim().is_empty()) {
                    report.push(issue("unexpected_target", "create_entity does not accept a target.", Some(&action.id), None, Some("target")));
                }
                if let Some(value) = action.arguments.get("position") {
                    validate_vec3_value(&mut report, &action.id, "position", value);
                }
                if let Some(value) = action.arguments.get("scale") {
                    validate_vec3_value(&mut report, &action.id, "scale", value);
                }
                if let Some(value) = action.arguments.get("entity") {
                    if !matches!(value, AbstractValue::String(_)) {
                        report.push(issue("invalid_argument_type", "Argument 'entity' must be a string.", Some(&action.id), None, Some("entity")));
                    }
                }
                created.insert(action.id.clone());
            }
            "apply_impulse" | "set_position" | "translate_entity" => {
                match action.target.as_deref().filter(|target| !target.trim().is_empty()) {
                    None => report.push(issue("missing_target", "Action requires a target entity created by an earlier action.", Some(&action.id), None, Some("target"))),
                    Some(target) if !created.contains(target) => report.push(issue("invalid_target", format!("Target '{target}' must reference an earlier create_entity action."), Some(&action.id), None, Some("target"))),
                    _ => {}
                }
                let argument = if action.operation == "apply_impulse" { "impulse" } else if action.operation == "set_position" { "position" } else { "delta" };
                match action.arguments.get(argument) {
                    None => report.push(issue("missing_argument", format!("Required argument '{argument}' is missing."), Some(&action.id), None, Some(argument))),
                    Some(value) => validate_vec3_value(&mut report, &action.id, argument, value),
                }
            }
            operation => report.push(issue("unknown_operation", format!("Unknown abstract operation '{operation}'."), Some(&action.id), None, None)),
        }
    }
    report
}

/// Validate lowered operations against the selected real VM catalog.
/// The validator does not trust node IDs, pin names, directions, types, or references
/// merely because they came from a local lowering handler.
pub fn validate_lowered_operations(
    operations: &[LoweredOperation],
    catalog: &CatalogSelection,
) -> AiValidationReport {
    let mut report = AiValidationReport::default();
    let catalog_ids = catalog.nodes.iter().map(|node| node.id.as_str()).collect::<BTreeSet<_>>();
    let mut action_nodes: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut all_nodes = BTreeMap::new();
    let mut action_order = BTreeMap::new();

    for (index, operation) in operations.iter().enumerate() {
        if operation.action_id.trim().is_empty() {
            report.push(issue("empty_action_id", "Lowered operation has an empty action id.", None, None, None));
        }
        if action_order.insert(operation.action_id.clone(), index).is_some() {
            report.push(issue("duplicate_action_id", format!("Lowered action id '{}' is duplicated.", operation.action_id), Some(&operation.action_id), None, None));
        }
        let mut aliases = BTreeMap::new();
        for (alias, pin) in &operation.output_aliases {
            if let Some(first) = operation.nodes.first() {
                aliases.insert(alias.clone(), format!("{}|{}", first.id, pin));
            } else {
                report.push(issue("orphan_output_alias", format!("Output alias '{alias}' has no lowered node."), Some(&operation.action_id), None, Some(pin)));
            }
        }
        action_nodes.insert(operation.action_id.clone(), aliases);

        for node in &operation.nodes {
            if all_nodes.insert(node.id.clone(), (operation.action_id.clone(), node.clone())).is_some() {
                report.push(issue("duplicate_node_id", format!("Lowered node id '{}' is duplicated.", node.id), Some(&operation.action_id), Some(&node.id), None));
            }
            if !catalog_ids.contains(node.node_id.as_str()) {
                report.push(issue("node_not_in_catalog", format!("VM node '{}' is not present in the selected capability catalog.", node.node_id), Some(&operation.action_id), Some(&node.id), None));
            }
            let Some(kind) = resolve_script_node_id(&node.node_id) else {
                report.push(issue("unknown_vm_node", format!("VM node id '{}' cannot be resolved.", node.node_id), Some(&operation.action_id), Some(&node.id), None));
                continue;
            };
            let (_, inputs, outputs) = script_node_spec(kind);
            for pin in inputs.iter().filter(|pin| {
                pin.dir == PinDir::Input && pin.ty != PinType::Exec && pin.default_value == PinDefault::None
            }) {
                if !node.inputs.contains_key(&pin.name) {
                    report.push(issue("missing_required_input", format!("Required input '{}' is not bound.", pin.name), Some(&operation.action_id), Some(&node.id), Some(&pin.name)));
                }
            }
            for (name, binding) in &node.inputs {
                let Some(pin) = inputs.iter().find(|pin| pin.name == *name && pin.dir == PinDir::Input) else {
                    report.push(issue("unknown_input_pin", format!("Input pin '{name}' does not exist on this VM node."), Some(&operation.action_id), Some(&node.id), Some(name)));
                    continue;
                };
                match binding {
                    InputBinding::Literal(value) => {
                        if let Some(value_type) = abstract_value_pin_type(value) {
                            if value_type != pin.ty {
                                report.push(issue("pin_type_mismatch", format!("Literal for '{name}' is {value_type:?}, but the VM input expects {:?}.", pin.ty), Some(&operation.action_id), Some(&node.id), Some(name)));
                            }
                        } else {
                            report.push(issue("invalid_numeric_value", format!("Literal for '{name}' contains a non-finite number."), Some(&operation.action_id), Some(&node.id), Some(name)));
                        }
                    }
                    InputBinding::Output(reference) => {
                        if pin.ty == PinType::Exec {
                            report.push(issue("exec_value_binding", "Execution pins must use exec_after, not a value output binding.", Some(&operation.action_id), Some(&node.id), Some(name)));
                        }
                        match action_order.get(&reference.action_id) {
                            None => report.push(issue("unknown_output_action", format!("Output reference points to unknown action '{}'.", reference.action_id), Some(&operation.action_id), Some(&node.id), Some(name))),
                            Some(source_index) if *source_index >= index => report.push(issue("forward_output_reference", format!("Output reference '{}' must point to an earlier action.", reference.action_id), Some(&operation.action_id), Some(&node.id), Some(name))),
                            Some(_) => {
                                let source = action_nodes.get(&reference.action_id).and_then(|aliases| aliases.get("entity"));
                                let source_node_id = source.and_then(|value| value.split_once('|')).map(|(id, _)| id);
                                let source_pin_name = source.and_then(|value| value.split_once('|')).map(|(_, pin)| pin);
                                let source_pin_type = source_node_id
                                    .and_then(|id| all_nodes.get(id))
                                    .and_then(|(_, source_node)| resolve_script_node_id(&source_node.node_id))
                                    .and_then(|kind| {
                                        let (_, _, source_outputs) = script_node_spec(kind);
                                        source_pin_name.and_then(|name| {
                                            source_outputs
                                                .iter()
                                                .find(|pin| pin.name == name && pin.dir == PinDir::Output)
                                                .map(|source_pin| source_pin.ty.clone())
                                        })
                                    });
                                match source_pin_type {
                                    None => report.push(issue("unknown_output_pin", format!("Action '{}' does not expose the referenced entity output.", reference.action_id), Some(&operation.action_id), Some(&node.id), Some(name))),
                                    Some(source_type) if source_type != pin.ty => report.push(issue("pin_type_mismatch", format!("Output '{}' is {:?}, but input '{name}' expects {:?}.", reference.output_pin, source_type, pin.ty), Some(&operation.action_id), Some(&node.id), Some(name))),
                                    Some(_) if reference.output_pin != "slot" => report.push(issue("unknown_output_pin", format!("Output pin '{}' is not exported by action '{}'.", reference.output_pin, reference.action_id), Some(&operation.action_id), Some(&node.id), Some(name))),
                                    Some(_) => {}
                                }
                            }
                        }
                    }
                }
            }
            if let Some(previous) = &node.exec_after {
                if let Some((previous_action, previous_node)) = all_nodes.get(previous) {
                    if previous_node.id == node.id {
                        report.push(issue("exec_self_reference", "A node cannot execute after itself.", Some(&operation.action_id), Some(&node.id), Some("exec")));
                    } else if previous_action != &operation.action_id && action_order.get(previous_action).is_some_and(|idx| *idx >= index) {
                        report.push(issue("exec_forward_reference", format!("Execution dependency '{previous}' must refer to an earlier action or node."), Some(&operation.action_id), Some(&node.id), Some("exec")));
                    }
                } else {
                    report.push(issue("unknown_exec_dependency", format!("Execution dependency '{previous}' does not exist earlier in the plan."), Some(&operation.action_id), Some(&node.id), Some("exec")));
                }
            }
            let has_exec_input = inputs.iter().any(|pin| pin.dir == PinDir::Input && pin.ty == PinType::Exec);
            let has_exec_output = outputs.iter().any(|pin| pin.dir == PinDir::Output && pin.ty == PinType::Exec);
            if node.exec_after.is_some() && !has_exec_input {
                report.push(issue("missing_exec_input", "Node has an execution dependency but no exec input pin.", Some(&operation.action_id), Some(&node.id), Some("exec")));
            }
            if node.exec_after.is_some() && !has_exec_output && node.id.ends_with(":body") {
                // A terminal node may legitimately have no exec output; only the
                // lowering convention for chained body nodes requires a continuation.
                report.push(issue("missing_exec_output", "A chained body node must expose an exec output.", Some(&operation.action_id), Some(&node.id), Some("exec")));
            }
        }
    }

    // Check execution dependency cycles independently of value-reference checks.
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for node_id in all_nodes.keys() {
        visit_exec(node_id, &all_nodes, &mut visiting, &mut visited, &mut report);
    }
    report
}

fn visit_exec(
    id: &str,
    nodes: &BTreeMap<String, (String, crate::ai_operations::LoweredNode)>,
    visiting: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
    report: &mut AiValidationReport,
) {
    if visited.contains(id) { return; }
    if !visiting.insert(id.to_owned()) {
        report.push(issue("exec_cycle", format!("Execution dependency cycle includes node '{id}'."), None, Some(id), Some("exec")));
        return;
    }
    if let Some((_, node)) = nodes.get(id) {
        if let Some(previous) = &node.exec_after {
            if nodes.contains_key(previous) {
                visit_exec(previous, nodes, visiting, visited, report);
            }
        }
    }
    visiting.remove(id);
    visited.insert(id.to_owned());
}

fn validate_vec3_value(
    report: &mut AiValidationReport,
    action_id: &str,
    argument: &str,
    value: &AbstractValue,
) {
    match value {
        AbstractValue::Vec3(values) if values.iter().all(|value| value.is_finite()) => {}
        AbstractValue::Vec3(_) => report.push(issue("invalid_numeric_value", format!("Argument '{argument}' contains a non-finite number."), Some(action_id), None, Some(argument))),
        _ => report.push(issue("invalid_argument_type", format!("Argument '{argument}' must be a Vec3."), Some(action_id), None, Some(argument))),
    }
}

fn abstract_value_pin_type(value: &AbstractValue) -> Option<PinType> {
    match value {
        AbstractValue::String(_) => Some(PinType::String),
        AbstractValue::Number(value) if value.is_finite() && (*value as f32).is_finite() => Some(PinType::Float),
        AbstractValue::Number(_) => None,
        AbstractValue::Boolean(_) => Some(PinType::Bool),
        AbstractValue::Vec3(values) if values.iter().all(|value| value.is_finite()) => Some(PinType::Vec3),
        AbstractValue::Vec3(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_catalog::select_script_ai_nodes;
    use crate::ai_operations::{OperationRegistry, AbstractValue};
    use std::collections::{BTreeMap, BTreeSet};

    fn action(id: &str, operation: &str) -> AbstractAction {
        AbstractAction { id: id.into(), operation: operation.into(), target: None, arguments: BTreeMap::new() }
    }

    #[test]
    fn validates_action_order_and_rejects_unknown_or_forward_targets() {
        let mut push = action("push", "apply_impulse");
        push.target = Some("cube".into());
        push.arguments.insert("impulse".into(), AbstractValue::Vec3([1.0, 0.0, 0.0]));
        let cube = action("cube", "create_entity");
        let report = validate_abstract_actions(&[push, cube]);
        assert!(!report.is_valid());
        assert!(report.issues.iter().any(|item| item.code == "invalid_target"));
    }

    #[test]
    fn validates_valid_cube_and_impulse_lowering() {
        let catalog = select_script_ai_nodes("add cube and push it", 12);
        let mut cube = action("cube", "create_entity");
        cube.arguments.insert("entity".into(), AbstractValue::String("cube".into()));
        let mut push = action("push", "apply_impulse");
        push.target = Some("cube".into());
        push.arguments.insert("impulse".into(), AbstractValue::Vec3([1.0, 0.0, 0.0]));
        let actions = vec![cube.clone(), push.clone()];
        assert!(validate_abstract_actions(&actions).is_valid());
        let registry = OperationRegistry::built_in();
        let mut known = BTreeSet::new();
        let mut lowered = Vec::new();
        for item in &actions {
            lowered.push(registry.lower(item, &catalog, &known).unwrap());
            if item.operation == "create_entity" { known.insert(item.id.clone()); }
        }
        let report = validate_lowered_operations(&lowered, &catalog);
        assert!(report.is_valid(), "{:?}", report.issues);
    }

    #[test]
    fn rejects_unknown_pins_and_non_finite_literals() {
        let catalog = select_script_ai_nodes("add cube", 12);
        let mut cube = action("cube", "create_entity");
        cube.arguments.insert("position".into(), AbstractValue::Vec3([f32::NAN, 0.0, 0.0]));
        assert!(validate_abstract_actions(&[cube.clone()]).issues.iter().any(|item| item.code == "invalid_numeric_value"));
        let lowered = OperationRegistry::built_in().lower(&action("cube", "create_entity"), &catalog, &BTreeSet::new()).unwrap();
        let mut bad = lowered;
        bad.nodes[0].inputs.insert("not_a_pin".into(), InputBinding::Literal(AbstractValue::String("x".into())));
        assert!(validate_lowered_operations(&[bad], &catalog).issues.iter().any(|item| item.code == "unknown_input_pin"));
    }

    #[test]
    fn diagnostics_are_bounded() {
        let mut actions = Vec::new();
        for index in 0..100 {
            actions.push(action("", "not_real"));
            if index == 0 { actions.push(action("same", "create_entity")); }
        }
        let report = validate_abstract_actions(&actions);
        assert!(report.issues.len() <= MAX_AI_VALIDATION_ISSUES);
        assert!(report.truncated);
    }
}
