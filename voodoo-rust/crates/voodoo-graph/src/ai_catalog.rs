//! Engine-owned Visual Script node catalog selection for AI-assisted authoring.
//!
//! This module is provider- and UI-independent. It derives descriptors from the real
//! VM node specifications and selects a compact capability subset before an AI call.

use crate::node::{PinDef, PinDefault, PinDir, PinType};
use crate::script_bytecode::EventKind;
use crate::script_compiler::{
    ScriptNodeCategory, ScriptNodeKind, script_node_catalog, script_node_category,
    script_node_spec,
};
use serde::{Deserialize, Serialize};

/// Serializable pin contract copied from the authoritative VM node specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogPin {
    pub name: String,
    pub direction: PinDir,
    pub value_type: PinType,
    pub default_value: PinDefault,
}

impl From<&PinDef> for CatalogPin {
    fn from(pin: &PinDef) -> Self {
        Self {
            name: pin.name.clone(),
            direction: pin.dir,
            value_type: pin.ty,
            default_value: pin.default_value.clone(),
        }
    }
}

/// One real VM node and the schema needed to understand its capabilities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogNode {
    /// Opaque key resolved by the engine with `resolve_script_node_id`.
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub keywords: Vec<String>,
    pub inputs: Vec<CatalogPin>,
    pub outputs: Vec<CatalogPin>,
}

/// Compact catalog context ready to serialize into an AI request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogSelection {
    pub query: String,
    pub nodes: Vec<CatalogNode>,
}

/// Export the complete VM node catalog as portable descriptors.
pub fn script_ai_catalog() -> Vec<CatalogNode> {
    script_node_catalog().iter().copied().map(describe_node).collect()
}

/// Select relevant nodes locally, before any AI/provider request.
///
/// Matching is deterministic and uses node titles, categories, pin names and a small
/// set of engine-authored semantic aliases. Structural helpers are added when room
/// remains in the requested limit.
pub fn select_script_ai_nodes(query: &str, max_nodes: usize) -> CatalogSelection {
    let limit = max_nodes.min(64);
    let query_tokens = tokenize(query);
    if limit == 0 || query_tokens.is_empty() {
        return CatalogSelection { query: query.to_owned(), nodes: Vec::new() };
    }

    let mut ranked: Vec<(i32, CatalogNode)> = script_node_catalog()
        .iter()
        .copied()
        .map(describe_node)
        .filter_map(|node| {
            let score = score_node(&node, &query_tokens);
            (score > 0).then_some((score, node))
        })
        .collect();

    ranked.sort_by(|(score_a, node_a), (score_b, node_b)| {
        score_b.cmp(score_a).then_with(|| node_a.id.cmp(&node_b.id))
    });

    // Reserve room for execution, physics and vector helpers instead of allowing
    // generic words such as "add" to crowd useful support nodes out of the context.
    let action_limit = if limit >= 5 { limit - 3 } else { limit };
    let mut nodes: Vec<CatalogNode> = ranked
        .into_iter()
        .take(action_limit)
        .map(|(_, node)| node)
        .collect();

    let needs_exec = nodes.iter().any(|node| {
        node.inputs.iter().any(|pin| pin.value_type == PinType::Exec)
    });
    if needs_exec && nodes.len() < limit {
        let start = describe_node(ScriptNodeKind::Event(EventKind::OnStart));
        if !nodes.iter().any(|node| node.id == start.id) {
            nodes.insert(0, start);
        }
    }

    // Applying an impulse only works on a body. Surface the collider capability
    // whenever an impulse action is selected so the generator can build a valid setup.
    let needs_body = nodes.iter().any(|node| {
        node.id == node_id(ScriptNodeKind::ApplyImpulse)
    });
    if needs_body && nodes.len() < limit {
        let collider = describe_node(ScriptNodeKind::AddConvexHullCollider);
        if !nodes.iter().any(|node| node.id == collider.id) {
            nodes.push(collider);
        }
    }

    let needs_vec3 = nodes.iter().any(|node| {
        node.inputs.iter().any(|pin| {
            pin.direction == PinDir::Input && pin.value_type == PinType::Vec3
        })
    });
    if needs_vec3 && nodes.len() < limit {
        let vector = describe_node(ScriptNodeKind::ConstVec3);
        if !nodes.iter().any(|node| node.id == vector.id) {
            nodes.push(vector);
        }
    }

    CatalogSelection { query: query.to_owned(), nodes }
}

/// Resolve a catalog key to the engine's actual VM node kind.
pub fn resolve_script_node_id(id: &str) -> Option<ScriptNodeKind> {
    script_node_catalog()
        .iter()
        .copied()
        .find(|kind| node_id(*kind) == id)
}

fn describe_node(kind: ScriptNodeKind) -> CatalogNode {
    let (title, inputs, outputs) = script_node_spec(kind);
    let category = script_node_category(kind);
    let (description, aliases) = node_semantics(kind, title, category);
    let mut keywords = aliases.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
    keywords.extend(tokenize(title));
    keywords.extend(tokenize(category.label()));
    keywords.sort();
    keywords.dedup();

    CatalogNode {
        id: node_id(kind),
        title: title.to_owned(),
        description,
        category: category.label().to_owned(),
        keywords,
        inputs: inputs.iter().map(CatalogPin::from).collect(),
        outputs: outputs.iter().map(CatalogPin::from).collect(),
    }
}

fn node_id(kind: ScriptNodeKind) -> String {
    // Reuse the enum's serde representation instead of maintaining a second registry.
    serde_json::to_string(&kind).unwrap_or_else(|_| format!("{kind:?}"))
}

fn node_semantics(
    kind: ScriptNodeKind,
    title: &str,
    category: ScriptNodeCategory,
) -> (String, &'static [&'static str]) {
    let (description, aliases) = match kind {
        ScriptNodeKind::AddMesh => (
            "Spawn a procedural primitive or mesh asset and return its entity slot.",
            &["add", "create", "spawn", "cube", "box", "sphere", "primitive", "mesh", "entity"][..],
        ),
        ScriptNodeKind::AddGlb => (
            "Spawn a GLB model from project assets and return its entity slot.",
            &["create", "spawn", "model", "glb", "asset", "entity"][..],
        ),
        ScriptNodeKind::ApplyImpulse => (
            "Apply a physics impulse to an entity slot. The target needs a physics body.",
            &["push", "shove", "force", "impulse", "physics", "launch", "kick", "throw"][..],
        ),
        ScriptNodeKind::SendImpulseRpc => (
            "Send an impulse operation to a networked entity.",
            &["network", "multiplayer", "rpc", "replicate", "remote"][..],
        ),
        ScriptNodeKind::SetPosition | ScriptNodeKind::TranslateEntity => (
            "Set an entity position or move it by a position delta.",
            &["position", "move", "translate", "location", "teleport", "place"][..],
        ),
        ScriptNodeKind::GetSceneObject => (
            "Find a scene entity by name and return its slot and found flag.",
            &["find", "lookup", "get", "entity", "object", "scene", "target", "name"][..],
        ),
        ScriptNodeKind::AddConvexHullCollider => (
            "Add a convex-hull physics collider and configure its motion and mass.",
            &["collider", "collision", "physics", "rigidbody", "body", "solid", "hull"][..],
        ),
        ScriptNodeKind::SwitchToRigidbody => (
            "Switch an entity physics body to dynamic rigidbody motion.",
            &["rigidbody", "dynamic", "physics", "body", "enable"][..],
        ),
        ScriptNodeKind::SwitchToKinematic => (
            "Switch an entity physics body to kinematic motion.",
            &["kinematic", "physics", "body", "enable"][..],
        ),
        ScriptNodeKind::ConstVec3 | ScriptNodeKind::ComposeVec3 => (
            "Provide or construct a three-dimensional vector value.",
            &["vector", "vec3", "direction", "position", "force", "impulse", "coordinates"][..],
        ),
        ScriptNodeKind::Event(EventKind::OnStart) => (
            "Execution event fired when the visual script starts.",
            &["start", "startup", "begin", "initialization", "event", "exec"][..],
        ),
        ScriptNodeKind::Event(EventKind::OnTick) => (
            "Execution event fired on each visual-script update.",
            &["tick", "update", "every", "frame", "loop", "event", "exec"][..],
        ),
        ScriptNodeKind::PlatformBranch => (
            "Route execution to the output matching the current runtime platform: Windows, Linux, macOS, HTML5, Android, iOS, or Other.",
            &["platform", "target", "operating system", "windows", "linux", "macos", "web", "html5", "android", "ios", "conditional", "branch"][..],
        ),
        ScriptNodeKind::Branch => (
            "Choose an execution path based on a boolean condition.",
            &["if", "else", "condition", "branch", "decision", "logic"][..],
        ),
        ScriptNodeKind::DespawnEntity => (
            "Remove an entity from the active scene.",
            &["delete", "remove", "destroy", "despawn", "entity", "object"][..],
        ),
        ScriptNodeKind::FireProjectile => (
            "Fire the projectile asset configured on a scene entity's launcher. Use this for turrets, soldiers, vehicles, and other non-controller objects.",
            &["projectile", "fire", "shoot", "launch", "launcher", "bullet", "missile", "turret"][..],
        ),
        ScriptNodeKind::AttachProjectileLauncher => (
            "Attach a reusable projectile asset as a launcher component on a scene entity. The launcher can be attached to any hierarchy object.",
            &["projectile", "attach", "launcher", "weapon", "equip", "mount", "asset", "entity"][..],
        ),
        ScriptNodeKind::DetachProjectileLauncher => (
            "Remove the projectile launcher component from a scene entity without deleting projectiles that have already been fired.",
            &["projectile", "detach", "remove", "launcher", "unequip", "unmount", "entity"][..],
        ),
        ScriptNodeKind::SetScale | ScriptNodeKind::ScaleEntity => (
            "Set or modify the scale of an entity.",
            &["scale", "size", "resize", "grow", "shrink", "entity"][..],
        ),
        _ => ("", &[][..]),
    };

    let description = if description.is_empty() {
        format!("{title} visual-script node in the {} category.", category.label())
    } else {
        description.to_owned()
    };
    (description, aliases)
}

fn score_node(node: &CatalogNode, query_tokens: &[String]) -> i32 {
    let title = tokenize(&node.title);
    let category = tokenize(&node.category);
    let description = tokenize(&node.description);
    let pins = node.inputs.iter().chain(node.outputs.iter())
        .flat_map(|pin| tokenize(&pin.name)).collect::<Vec<_>>();

    query_tokens.iter().fold(0, |score, token| {
        // Generic verbs occur in many node names; don't let "add" or "set" drown
        // out the task's meaningful noun/action ("cube", "push", "impulse", etc.).
        let generic_verb = matches!(token.as_str(), "add" | "set" | "get" | "apply");
        let title_weight = if generic_verb { 1 } else { 6 };
        let keyword_weight = if generic_verb { 1 } else { 4 };
        score
            + if title.iter().any(|candidate| candidate == token) { title_weight } else { 0 }
            + if node.keywords.iter().any(|candidate| candidate == token) { keyword_weight } else { 0 }
            + if category.iter().any(|candidate| candidate == token) { 2 } else { 0 }
            + if description.iter().any(|candidate| candidate == token) { 1 } else { 0 }
            + if pins.iter().any(|candidate| candidate == token) { 1 } else { 0 }
    })
}

fn tokenize(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .filter(|token| !matches!(token.as_str(), "a" | "an" | "and" | "for" | "it" | "the" | "to"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_finds_spawn_and_impulse_capabilities() {
        let selection = select_script_ai_nodes("add cube and push it", 12);
        let titles = selection.nodes.iter().map(|node| node.title.as_str()).collect::<Vec<_>>();
        assert!(titles.contains(&"Add Mesh / Asset"));
        assert!(titles.contains(&"Apply Jolt Impulse"));
        assert!(titles.contains(&"Event: OnStart"));
        assert!(titles.contains(&"Add Hull Collider"));
        assert!(titles.contains(&"Vec3"));
    }

    #[test]
    fn descriptors_resolve_and_preserve_real_pin_contracts() {
        let catalog = script_ai_catalog();
        let add_mesh = catalog.iter().find(|node| node.title == "Add Mesh / Asset").unwrap();
        assert_eq!(resolve_script_node_id(&add_mesh.id), Some(ScriptNodeKind::AddMesh));
        assert!(add_mesh.inputs.iter().any(|pin| pin.name == "source" && pin.value_type == PinType::String));
        assert!(add_mesh.outputs.iter().any(|pin| pin.name == "slot" && pin.value_type == PinType::Float));
    }

    #[test]
    fn selection_is_bounded_and_empty_queries_return_nothing() {
        assert!(select_script_ai_nodes("  ", 10).nodes.is_empty());
        assert!(select_script_ai_nodes("physics impulse", 2).nodes.len() <= 2);
        assert!(select_script_ai_nodes("physics impulse", 0).nodes.is_empty());
    }
}
