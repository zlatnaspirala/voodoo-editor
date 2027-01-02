use egui::{ComboBox, Context, ScrollArea, Window};
use std::collections::BTreeMap;
use voodoo_core::EntityId;
use voodoo_gltf::{ImportedNode, ImportedSkin};

/// Semantic humanoid roles are independent of source-rig bone indices.
/// Mixamo names are recognized as a preset, but custom rigs remain editable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HumanoidBoneRole {
    Hips,
    Spine,
    Chest,
    Neck,
    Head,
    LeftShoulder,
    LeftUpperArm,
    LeftLowerArm,
    LeftHand,
    RightShoulder,
    RightUpperArm,
    RightLowerArm,
    RightHand,
    LeftUpperLeg,
    LeftLowerLeg,
    LeftFoot,
    RightUpperLeg,
    RightLowerLeg,
    RightFoot,
}

impl HumanoidBoneRole {
    pub const ALL: [Self; 19] = [
        Self::Hips, Self::Spine, Self::Chest, Self::Neck, Self::Head,
        Self::LeftShoulder, Self::LeftUpperArm, Self::LeftLowerArm, Self::LeftHand,
        Self::RightShoulder, Self::RightUpperArm, Self::RightLowerArm, Self::RightHand,
        Self::LeftUpperLeg, Self::LeftLowerLeg, Self::LeftFoot,
        Self::RightUpperLeg, Self::RightLowerLeg, Self::RightFoot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hips => "Hips / Pelvis",
            Self::Spine => "Spine",
            Self::Chest => "Chest",
            Self::Neck => "Neck",
            Self::Head => "Head",
            Self::LeftShoulder => "Left Shoulder",
            Self::LeftUpperArm => "Left Upper Arm",
            Self::LeftLowerArm => "Left Forearm",
            Self::LeftHand => "Left Hand",
            Self::RightShoulder => "Right Shoulder",
            Self::RightUpperArm => "Right Upper Arm",
            Self::RightLowerArm => "Right Forearm",
            Self::RightHand => "Right Hand",
            Self::LeftUpperLeg => "Left Upper Leg",
            Self::LeftLowerLeg => "Left Lower Leg",
            Self::LeftFoot => "Left Foot",
            Self::RightUpperLeg => "Right Upper Leg",
            Self::RightLowerLeg => "Right Lower Leg",
            Self::RightFoot => "Right Foot",
        }
    }

    fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Hips => &["hips", "hip", "pelvis"],
            Self::Spine => &["spine", "spine1", "spine01"],
            Self::Chest => &["chest", "upperchest", "spine2", "spine02"],
            Self::Neck => &["neck", "neck1"],
            Self::Head => &["head"],
            Self::LeftShoulder => &["leftshoulder", "leftclavicle", "claviclel"],
            Self::LeftUpperArm => &["leftarm", "leftupperarm", "upperarml"],
            Self::LeftLowerArm => &["leftforearm", "leftlowerarm", "lowerarml"],
            Self::LeftHand => &["lefthand", "handl"],
            Self::RightShoulder => &["rightshoulder", "rightclavicle", "clavicler"],
            Self::RightUpperArm => &["rightarm", "rightupperarm", "upperarmr"],
            Self::RightLowerArm => &["rightforearm", "rightlowerarm", "lowerarmr"],
            Self::RightHand => &["righthand", "handr"],
            Self::LeftUpperLeg => &["leftupleg", "leftupperleg", "thighl"],
            Self::LeftLowerLeg => &["leftleg", "leftlowerleg", "calfl"],
            Self::LeftFoot => &["leftfoot", "footl"],
            Self::RightUpperLeg => &["rightupleg", "rightupperleg", "thighr"],
            Self::RightLowerLeg => &["rightleg", "rightlowerleg", "calfr"],
            Self::RightFoot => &["rightfoot", "footr"],
        }
    }
}

/// Compact, versioned character profile stored as an internal project asset.
/// Bone paths are used instead of transient node indices so harmless importer ordering
/// changes do not silently remap a humanoid role to a different joint.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CharacterRigProfile {
    pub schema_version: u32,
    pub source_model_asset: String,
    pub bindings: Vec<CharacterBoneBinding>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CharacterBoneBinding {
    pub role: HumanoidBoneRole,
    pub node_path: String,
}

#[derive(Debug, Clone)]
pub struct CharacterRigData {
    pub root_entity: EntityId,
    pub node_entities: Vec<EntityId>,
    pub nodes: Vec<ImportedNode>,
    pub skins: Vec<ImportedSkin>,
    pub source_model_asset: String,
    pub profile_asset: Option<String>,
    pub role_mapping: BTreeMap<HumanoidBoneRole, Option<usize>>,
}

impl CharacterRigData {
    pub fn new(
        root_entity: EntityId,
        node_entities: Vec<EntityId>,
        nodes: Vec<ImportedNode>,
        skins: Vec<ImportedSkin>,
        source_model_asset: String,
    ) -> Self {
        let joint_nodes: Vec<usize> = skins.iter()
            .flat_map(|skin| skin.joints.iter().copied())
            .collect();
        let mut role_mapping = BTreeMap::new();
        for role in HumanoidBoneRole::ALL {
            let found = joint_nodes.iter().copied().find(|&index| {
                nodes.get(index).is_some_and(|node| {
                    let name = normalize_bone_name(&node.name);
                    role.aliases().iter().any(|alias| name == *alias)
                })
            });
            role_mapping.insert(role, found);
        }
        Self { root_entity, node_entities, nodes, skins, source_model_asset, profile_asset: None, role_mapping }
    }


    pub fn to_profile(&self) -> CharacterRigProfile {
        let bindings = self.role_mapping.iter().filter_map(|(role, node_index)| {
            let node_index = (*node_index)?;
            Some(CharacterBoneBinding { role: *role, node_path: self.node_path(node_index)? })
        }).collect();
        CharacterRigProfile { schema_version: 1, source_model_asset: self.source_model_asset.clone(), bindings }
    }

    pub fn apply_profile(&mut self, profile: &CharacterRigProfile) {
        for role in HumanoidBoneRole::ALL {
            self.role_mapping.insert(role, None);
        }
        for binding in &profile.bindings {
            if let Some((index, _)) = self.nodes.iter().enumerate()
                .find(|(index, _)| self.node_path(*index).as_deref() == Some(binding.node_path.as_str()))
            {
                self.role_mapping.insert(binding.role, Some(index));
            }
        }
    }

    fn node_path(&self, node_index: usize) -> Option<String> {
        let mut chain = Vec::new();
        let mut current = Some(node_index);
        while let Some(index) = current {
            let node = self.nodes.get(index)?;
            chain.push(node.name.clone());
            current = node.parent;
            if chain.len() > self.nodes.len() { return None; }
        }
        chain.reverse();
        Some(chain.join("/"))
    }

    pub fn joint_nodes(&self) -> Vec<usize> {
        let mut joints: Vec<usize> = self.skins.iter()
            .flat_map(|skin| skin.joints.iter().copied())
            .collect();
        joints.sort_unstable();
        joints.dedup();
        joints
    }
}

fn normalize_bone_name(name: &str) -> String {
    let mut normalized = name.to_ascii_lowercase();
    normalized = normalized.replace("mixamorig", "");
    normalized.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

#[derive(Debug, Default)]
pub struct CharacterEditorState {
    pub open: bool,
    active_root: Option<EntityId>,
    selected_node: Option<usize>,
    selected_skin: usize,
}

impl CharacterEditorState {
    pub fn open_for(&mut self, root: EntityId) {
        self.active_root = Some(root);
        self.selected_node = None;
        self.selected_skin = 0;
        self.open = true;
    }

    /// Draws the dedicated character workspace. Returns true when a rig mapping changes.
    pub fn draw(
        &mut self,
        ctx: &Context,
        rigs: &mut [CharacterRigData],
        selected_entity: Option<EntityId>,
    ) -> bool {
        if let Some(selected) = selected_entity {
            if let Some(rig) = rigs.iter().find(|rig| {
                rig.root_entity == selected || rig.node_entities.contains(&selected)
            }) {
                if self.active_root != Some(rig.root_entity) {
                    self.active_root = Some(rig.root_entity);
                    self.selected_node = None;
                    self.selected_skin = 0;
                }
            }
        }
        let rig_index = self.active_root.and_then(|root| {
            rigs.iter().position(|rig| rig.root_entity == root)
        });
        if !self.open {
            return false;
        }

        let mut changed = false;
        Window::new("Voodoo Character Editor")
            .open(&mut self.open)
            .default_size([900.0, 620.0])
            .min_width(620.0)
            .show(ctx, |ui| {
                let Some(index) = rig_index else {
                    ui.heading("No imported skeletal character selected");
                    ui.label("Select a GLB character with a glTF skin, then open Character Editor from Tools.");
                    return;
                };
                let rig = &mut rigs[index];
                ui.horizontal(|ui| {
                    ui.strong("Character Rig");
                    ui.separator();
                    ui.label(format!("{} nodes", rig.nodes.len()));
                    ui.label(format!("{} skins", rig.skins.len()));
                    ui.label(format!("{} mapped roles", rig.role_mapping.values().filter(|v| v.is_some()).count()));
                });
                ui.separator();

                ui.columns(2, |columns| {
                    columns[0].heading("Skeleton Hierarchy");
                    columns[0].label("Imported GLB node tree");
                    ScrollArea::vertical().id_salt("character_bone_tree").show(&mut columns[0], |ui| {
                        for (node_index, node) in rig.nodes.iter().enumerate() {
                            let mut depth = 0usize;
                            let mut parent = node.parent;
                            while let Some(parent_index) = parent {
                                depth += 1;
                                parent = rig.nodes.get(parent_index).and_then(|n| n.parent);
                                if depth > rig.nodes.len() { break; }
                            }
                            let is_joint = rig.skins.iter().any(|skin| skin.joints.contains(&node_index));
                            ui.horizontal(|ui| {
                                ui.add_space((depth as f32 * 12.0).min(180.0));
                                let marker = if is_joint { "🦴" } else if node.skin_index.is_some() { "◈" } else if !node.mesh_indices.is_empty() { "▣" } else { "◇" };
                                let selected = self.selected_node == Some(node_index);
                                if ui.selectable_label(selected, format!("{marker} {}", node.name)).clicked() {
                                    self.selected_node = Some(node_index);
                                }
                            });
                        }
                    });

                    columns[1].heading("Voodoo Standard Humanoid");
                    if rig.skins.is_empty() {
                        columns[1].label("No glTF skin was found. This model can still be inspected as a node hierarchy.");
                    } else {
                        let skin_label = rig.skins.get(self.selected_skin)
                            .map(|skin| skin.name.as_str()).unwrap_or("Select skin");
                        ComboBox::from_id_salt("character_editor_skin")
                            .selected_text(skin_label)
                            .show_ui(&mut columns[1], |ui| {
                                for (skin_index, skin) in rig.skins.iter().enumerate() {
                                    ui.selectable_value(&mut self.selected_skin, skin_index, &skin.name);
                                }
                            });
                        columns[1].label("Mixamo-compatible auto-detection; all assignments remain editable.");
                        let joint_nodes = rig.joint_nodes();
                        ScrollArea::vertical().id_salt("character_role_mapping").show(&mut columns[1], |ui| {
                            for role in HumanoidBoneRole::ALL {
                                let mapping = rig.role_mapping.entry(role).or_insert(None);
                                let selected_name = (*mapping).and_then(|idx| rig.nodes.get(idx))
                                    .map(|node| node.name.as_str()).unwrap_or("Not mapped");
                                ui.horizontal(|ui| {
                                    ui.label(role.label());
                                    ComboBox::from_id_salt(("character_role", role))
                                        .width(170.0)
                                        .selected_text(selected_name)
                                        .show_ui(ui, |ui| {
                                            changed |= ui.selectable_value(mapping, None, "Not mapped").changed();
                                            for &joint_index in &joint_nodes {
                                                if let Some(node) = rig.nodes.get(joint_index) {
                                                    changed |= ui.selectable_value(
                                                        mapping,
                                                        Some(joint_index),
                                                        node.name.as_str(),
                                                    ).changed();
                                                }
                                            }
                                        });
                                });
                            }
                        });
                    }
                });

                ui.separator();
                if let Some(node_index) = self.selected_node {
                    if let Some(node) = rig.nodes.get(node_index) {
                        ui.label(format!("Selected node: {}  |  Parent: {}", node.name,
                            node.parent.and_then(|p| rig.nodes.get(p)).map(|p| p.name.as_str()).unwrap_or("None")));
                    }
                } else {
                    ui.label("Select a bone or node to inspect it.");
                }
                ui.weak("Rig metadata only: skinned vertex deformation and ragdoll simulation are not enabled by this editor stage.");
                ui.weak("Rig mappings are saved in an internal character profile asset.");
            });
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_bone_name, CharacterBoneBinding, CharacterRigProfile, HumanoidBoneRole};


    #[test]
    fn character_profile_round_trips_compact_asset_references_and_bone_paths() {
        let profile = CharacterRigProfile {
            schema_version: 1,
            source_model_asset: "characters/hero.glb".into(),
            bindings: vec![CharacterBoneBinding {
                role: HumanoidBoneRole::LeftUpperArm,
                node_path: "Armature/Hips/Spine/LeftArm".into(),
            }],
        };
        let json = serde_json::to_string(&profile).unwrap();
        let decoded: CharacterRigProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.schema_version, 1);
        assert_eq!(decoded.source_model_asset, "characters/hero.glb");
        assert_eq!(decoded.bindings.len(), 1);
        assert_eq!(decoded.bindings[0].role, HumanoidBoneRole::LeftUpperArm);
        assert_eq!(decoded.bindings[0].node_path, "Armature/Hips/Spine/LeftArm");
    }

    #[test]
    fn normalizes_mixamo_namespace_and_prefix() {
        assert_eq!(normalize_bone_name("mixamorig:Hips"), "hips");
        assert_eq!(normalize_bone_name("mixamorigLeftForeArm"), "leftforearm");
    }

    #[test]
    fn normalizes_common_custom_rig_names() {
        assert_eq!(normalize_bone_name("Left_Upper_Arm"), "leftupperarm");
        assert_eq!(normalize_bone_name("RightFoot"), "rightfoot");
    }
}

