use glam::{EulerRot, Quat, Vec3};
use voodoo_core::{CameraUpdateMode, EntityId, LightKind, MaterialId, ProjectionMode, Scene, VertexAnimMode};
use voodoo_render::VoodooRenderer;
use voodoo_render::texture_atlas::{AtlasImage, build_texture_atlas};
use voodoo_rhi::RhiDevice;
use voodoo_gltf::{
    BlockingVolumesDocument, TerrainPreset,
};
use voodoo_net::{NetEmitMask, NetTransport, NetworkSession, ReplicationPacket};
use voodoo_physics::{MotionType, PhysicsWorld, SoftBodyKind, SoftBodySettings};
use crate::project::{SavedDestructionMesh, SavedProjectileAsset, SavedProjectileLauncher};
use crate::ui::game_ui::{UiCanvas, UiElementKind, UiTextAlign};
use crate::assets::{AssetKind, AssetRegistry};
use voodoo_gltf::{NormalMapType, PbrMaterialTextureSet};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn compact_asset_label(path: &str) -> String {
    const MAX_CHARS: usize = 34;
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= MAX_CHARS {
        return path.to_owned();
    }
    // Keep the useful end of an asset path visible (folder + filename).
    let tail: String = chars[chars.len() - (MAX_CHARS - 2)..].iter().collect();
    format!("…/{tail}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingSpawnKind {
    SceneEntity,
    CameraTarget,
    Cube,
    Sphere,
    PlanarWater,
    FluidSimulation,
    Text3D,
}

fn draw_texture_slot(
    ui: &mut egui::Ui,
    label: &str,
    tooltip: &str,
    material_id: MaterialId,
    selected: &mut Option<String>,
    assets: &AssetRegistry,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(label).on_hover_text(tooltip);
        let combo_width = (ui.available_width() - 4.0).max(140.0);
        egui::ComboBox::from_id_salt((label, material_id))
            .width(combo_width)
            .selected_text(selected.as_deref().map(compact_asset_label).unwrap_or_else(|| "None".to_owned()))
            .show_ui(ui, |ui| {
                let popup_width = ui.available_width().max(230.0);
                ui.set_min_width(popup_width);
                ui.set_max_width(popup_width);
                if ui.add_sized([ui.available_width(), 22.0], egui::SelectableLabel::new(selected.is_none(), "None")).clicked() {
                    *selected = None;
                    changed = true;
                }
                for entry in assets.entries.iter().filter(|entry| entry.kind == AssetKind::Texture) {
                    let row_width = ui.available_width();
                    if ui.add_sized([row_width, 22.0], egui::SelectableLabel::new(selected.as_deref() == Some(entry.rel_path.as_str()), compact_asset_label(&entry.rel_path))).on_hover_text(&entry.rel_path).clicked() {
                        *selected = Some(entry.rel_path.clone());
                        changed = true;
                    }
                }
            });
    });
    changed
}

pub(crate) fn sync_material_texture_atlas(
    renderer: &mut VoodooRenderer,
    rhi: &mut dyn RhiDevice,
    material_sets: &HashMap<MaterialId, PbrMaterialTextureSet>,
    assets: &AssetRegistry,
) {
    let mut paths = BTreeSet::new();
    for set in material_sets.values() {
        for path in [
            set.base_color.as_ref(),
            set.normal.as_ref(),
            set.roughness.as_ref(),
            set.metallic.as_ref(),
            set.ao.as_ref(),
            set.orm.as_ref(),
            set.displacement.as_ref(),
        ].into_iter().flatten() {
            paths.insert(path.clone());
        }
    }

    let mut images = BTreeMap::new();
    for path in paths {
        if let Ok(Some(decoded)) = assets.decode_texture(&path) {
            images.insert(path.clone(), AtlasImage {
                key: path,
                width: decoded.width,
                height: decoded.height,
                rgba8: decoded.rgba8,
            });
        }
    }
    let atlas_images: Vec<AtlasImage> = images.into_values().collect();
    if let Ok(atlas) = build_texture_atlas(&atlas_images, 4096) {
        renderer.upload_material_texture_atlas(rhi, &atlas, material_sets);
    }
}

fn draw_material_controls(
    ui: &mut egui::Ui,
    renderer: &mut VoodooRenderer,
    rhi: &mut dyn RhiDevice,
    material_id: MaterialId,
    textures: &mut PbrMaterialTextureSet,
    assets: &AssetRegistry,
) -> bool {
    let Some((mut base_color, mut metallic, mut roughness, mut emissive)) =
        renderer.material_snapshot(material_id)
    else {
        ui.colored_label(egui::Color32::YELLOW, "Material slot is unavailable.");
        return false;
    };

    let mut changed = false;
    ui.separator();
    ui.label("PBR Texture Maps");
    changed |= draw_texture_slot(ui, "Diffuse / Base Color", "Albedo texture. Surface color without baked lighting.", material_id, &mut textures.base_color, assets);
    changed |= draw_texture_slot(ui, "AO", "Grayscale ambient occlusion: creases, corners and cavities.", material_id, &mut textures.ao, assets);
    changed |= draw_texture_slot(ui, "AO / Rough / Metal (ORM)", "Packed channels: R = AO, G = Roughness, B = Metallic.", material_id, &mut textures.orm, assets);
    changed |= draw_texture_slot(ui, "Rough", "Black = smooth reflections; white = rough, blurry reflections.", material_id, &mut textures.roughness, assets);
    changed |= draw_texture_slot(ui, "Metallic", "Grayscale metalness: black = dielectric, white = metal.", material_id, &mut textures.metallic, assets);
    changed |= draw_texture_slot(ui, "Displacement", "Height map for geometry displacement or parallax mapping.", material_id, &mut textures.displacement, assets);
    changed |= draw_texture_slot(ui, "Normal", "Tangent-space normal map used for lighting.", material_id, &mut textures.normal, assets);
    ui.horizontal(|ui| {
        ui.label("Normal convention");
        egui::ComboBox::from_id_salt(("normal_map_type", material_id))
            .selected_text(match textures.normal_map_type { NormalMapType::DirectX => "DirectX (Y−)", NormalMapType::OpenGL => "OpenGL (Y+)" })
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut textures.normal_map_type, NormalMapType::DirectX, "DirectX (Y−)").changed();
                changed |= ui.selectable_value(&mut textures.normal_map_type, NormalMapType::OpenGL, "OpenGL (Y+)").changed();
            });
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Base Color");
        let mut rgb = [base_color[0], base_color[1], base_color[2]];
        if ui.color_edit_button_rgb(&mut rgb).changed() {
            base_color[..3].copy_from_slice(&rgb);
            changed = true;
        }
    });
    changed |= ui
        .add(egui::Slider::new(&mut metallic, 0.0..=1.0).text("Metallic"))
        .changed();
    changed |= ui
        .add(egui::Slider::new(&mut roughness, 0.04..=1.0).text("Roughness"))
        .changed();
    ui.horizontal(|ui| {
        ui.label("Emissive");
        if ui.color_edit_button_rgb(&mut emissive).changed() {
            changed = true;
        }
    });

    if changed {
        renderer.update_material(rhi, material_id, base_color, metallic, roughness, emissive);
    }
    changed
}

pub struct HierarchyUiState {
    pub selected_entity: Option<EntityId>,
    pub selected_ui_element: Option<u32>,
    pub signal_url: String,
    pub room_name: String,
    pub use_matchmaking: bool,
    pub matchmaking_queue: String,
    pub matchmaking_region: String,
    pub matchmaking_max_players: u16,
    pub terrain_preset: TerrainPreset,
    pub terrain_height_scale: f32,
    pub terrain_json: String,
    pub terrain_status: String,
    pub pending_terrain_spawn: Option<BlockingVolumesDocument>,
    pub pending_terrain_export: bool,
    pub pending_spawn_object: Option<PendingSpawnKind>,
    /// Text components edited in the inspector and awaiting mesh regeneration.
    pub pending_text_3d_updates: Vec<EntityId>,
    pub pending_spawn_geometry: Option<String>,
    pub pending_create_subscript: Option<EntityId>,
    pub pending_open_subscript: Option<EntityId>,
    pub pending_delete_entity: Option<EntityId>,
    pub scene_modified: bool,
    pub material_textures: HashMap<MaterialId, PbrMaterialTextureSet>,
    /// Asset path associated with each renderer material handle.
    pub material_assets: HashMap<(EntityId, MaterialId), String>,
    /// Material asset assignments are applied by the app after the hierarchy UI pass.
    pub pending_material_assignments: Vec<(EntityId, MaterialId, String)>,
    pub pending_material_edits: Vec<MaterialId>,
    /// Material asset requested for opening in the shader graph editor.
    pub pending_open_material_graph: Option<String>,
    /// Inline material handles queued for conversion into reusable .material assets.
    pub pending_create_material_assets: Vec<(EntityId, MaterialId)>,
    /// XPBD components authored for scene entities.
    pub soft_body_settings: HashMap<EntityId, SoftBodySettings>,
    /// Projectile launchers are entity components; assets are shared by stable project ID.
    pub projectile_launchers: HashMap<EntityId, SavedProjectileLauncher>,
    /// Per-entity Destruction Mesh settings; generated fragments are runtime-only.
    pub destruction_meshes: HashMap<EntityId, SavedDestructionMesh>,
    /// Entity whose geometry should be sliced after the inspector pass.
    pub pending_destruction_slice: Option<EntityId>,
    /// Remembers the asset selected in the attach picker for each hierarchy entity.
    pub projectile_asset_selection: HashMap<EntityId, u64>,
    pub pending_soft_body_updates: Vec<EntityId>,
    pub pending_remove_soft_body: Option<EntityId>,
    pub pending_fluid_updates: Vec<EntityId>,
    pub pending_remove_fluid: Option<EntityId>,
}

impl Default for HierarchyUiState {
    fn default() -> Self {
        Self {
            selected_entity: None,
            selected_ui_element: None,
            signal_url: "ws://127.0.0.1:9090/ws".into(),
            room_name: "arena-01".into(),
            use_matchmaking: false,
            matchmaking_queue: "default".into(),
            matchmaking_region: "global".into(),
            matchmaking_max_players: 2,
            terrain_preset: TerrainPreset::RollingHills,
            terrain_height_scale: 2.5,
            terrain_json: String::new(),
            terrain_status: String::new(),
            pending_terrain_spawn: None,
            pending_terrain_export: false,
            pending_spawn_object: None,
            pending_text_3d_updates: Vec::new(),
            pending_spawn_geometry: None,
            pending_create_subscript: None,
            pending_open_subscript: None,
            pending_delete_entity: None,
            scene_modified: false,
            material_textures: HashMap::new(),
            material_assets: HashMap::new(),
            pending_material_assignments: Vec::new(),
            pending_material_edits: Vec::new(),
            pending_open_material_graph: None,
            pending_create_material_assets: Vec::new(),
            soft_body_settings: HashMap::new(),
            projectile_launchers: HashMap::new(),
            destruction_meshes: HashMap::new(),
            pending_destruction_slice: None,
            projectile_asset_selection: HashMap::new(),
            pending_soft_body_updates: Vec::new(),
            pending_remove_soft_body: None,
            pending_fluid_updates: Vec::new(),
            pending_remove_fluid: None,
        }
    }
}

impl HierarchyUiState {
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        scene: &mut Scene,
        physics: &mut PhysicsWorld,
        net: &mut NetworkSession,
        renderer: &mut VoodooRenderer,
        assets: &AssetRegistry,
        rhi: &mut dyn RhiDevice,
        ui_canvas: &mut UiCanvas,
        sub_scripts: &std::collections::HashMap<EntityId, crate::project::SubScriptData>,
        hidden_entities: &std::collections::HashSet<EntityId>,
        imported_animations: &[(voodoo_gltf::AnimationClip, Vec<EntityId>, bool, f32, f32, f32, bool)],
        fluid_settings: &mut HashMap<EntityId, voodoo_runtime::fluid::FluidSettings>,
        projectile_assets: &[SavedProjectileAsset],
    ) {
        ui.horizontal(|ui| {
            ui.heading("Scene Hierarchy");
            if ui.small_button("+ Scene Entity")
                .on_hover_text("Create a transform-only scene point with no mesh or render geometry")
                .clicked()
            {
                self.pending_spawn_object = Some(PendingSpawnKind::SceneEntity);
                self.scene_modified = true;
            }
        });
        ui.label(format!(
            "Entities: {} | Meshes: {} | Splats: {}",
            scene.entities.len(),
            scene.instances.len(),
            scene.splat_instances.len()
        ));
        ui.separator();

        // Keep the entity list in its own bounded viewport. Seven rows remain
        // visible at once; additional entities scroll here independently.
        egui::ScrollArea::vertical()
            .id_salt("hierarchy_entity_list_scroll")
            .max_height(7.0 * 23.0 + ui.spacing().item_spacing.y * 6.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (id, meta) in &scene.entities {
                    if hidden_entities.contains(&id) {
                        continue;
                    }
                    let name = &meta.name;
                    let active = meta.active;
                    let parent = scene.parent(id);
                    let selected = self.selected_entity == Some(id);
                    let mut row_clicked = false;
                    ui.horizontal(|ui| {
                        if parent.is_some() { ui.label("->"); }
                        let name_widget = ui.add_sized(
                            [ui.available_width() * 0.55, 23.0],
                            egui::SelectableLabel::new(selected, name.as_str()),
                        );
                        row_clicked = name_widget.clicked();
                        if !active { ui.weak("inactive"); }
                        if physics.has_body(id) { ui.weak("phy"); }
                        if scene.kinematic.bodies.values().any(|body| body.entity == Some(id)) { ui.weak("kinematic"); }
                        if scene.instances.iter().any(|instance| instance.entity == id) { ui.weak("mesh"); }
                        if scene.splat_instances.iter().any(|splat| splat.entity == id) { ui.weak("splat"); }
                        if fluid_settings.contains_key(&id) { ui.weak("fluid"); }
                        if self.destruction_meshes.contains_key(&id) { ui.weak("destruction"); }
                        if imported_animations.iter().any(|(_, entities, _, _, _, _, _)| entities.contains(&id)) { ui.weak("animation"); }
                        if let Some(ss) = sub_scripts.get(&id) { ui.weak(if ss.is_controller { "controller" } else { "sub" }); }
                    });
                    if row_clicked {
                        self.selected_entity = Some(id);
                        self.selected_ui_element = None;
                    }
                }
            });

            ui.separator();
            ui.collapsing("App & Game UI", |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut ui_canvas.enabled, "Active HUD");
            });

            // Quick add toolbar
            ui.horizontal_wrapped(|ui| {
                ui.label("Add UI:");
                if ui.small_button("➕ Panel").on_hover_text("Add Container Panel").clicked() {
                    let id = ui_canvas.add_panel("Panel", 20.0, 20.0, 260.0, 180.0);
                    self.selected_ui_element = Some(id);
                    self.selected_entity = None;
                    self.scene_modified = true;
                }
                if ui.small_button("🔘 Button").on_hover_text("Add Interactive Button").clicked() {
                    let parent = self.selected_ui_element.filter(|&id| ui_canvas.find_by_id(id).map_or(false, |e| e.kind == UiElementKind::Panel));
                    let id = ui_canvas.add_button("Button", parent, 20.0, 20.0, 140.0, 40.0, "Click Me");
                    self.selected_ui_element = Some(id);
                    self.selected_entity = None;
                    self.scene_modified = true;
                }
                if ui.small_button("🔲 Switch").on_hover_text("Add Toggle Switch").clicked() {
                    let parent = self.selected_ui_element.filter(|&id| ui_canvas.find_by_id(id).map_or(false, |e| e.kind == UiElementKind::Panel));
                    let id = ui_canvas.add_switch("Switch", parent, 20.0, 20.0, 150.0, 32.0, "Toggle Option", true);
                    self.selected_ui_element = Some(id);
                    self.selected_entity = None;
                    self.scene_modified = true;
                }
                if ui.small_button("🔤 Label").on_hover_text("Add Text Label").clicked() {
                    let parent = self.selected_ui_element.filter(|&id| ui_canvas.find_by_id(id).map_or(false, |e| e.kind == UiElementKind::Panel));
                    let id = ui_canvas.add_label("Label", parent, 20.0, 20.0, 160.0, 28.0, "Status Text", 16.0);
                    self.selected_ui_element = Some(id);
                    self.selected_entity = None;
                    self.scene_modified = true;
                }
                if ui.small_button("🎚️ Slider").on_hover_text("Add Value Slider").clicked() {
                    let parent = self.selected_ui_element.filter(|&id| ui_canvas.find_by_id(id).map_or(false, |e| e.kind == UiElementKind::Panel));
                    let id = ui_canvas.add_slider("Slider", parent, 20.0, 20.0, 180.0, 36.0, 0.5, 0.0, 1.0);
                    self.selected_ui_element = Some(id);
                    self.selected_entity = None;
                    self.scene_modified = true;
                }
            });

            // Dedicated UI Canvas Tree Container
            // Keep the UI tree inside the same hierarchy viewport.
            ui.vertical(|ui| {
                let canvas_selected = self.selected_ui_element == Some(0);
                let canvas_row = ui.add_sized(
                    [ui.available_width(), 23.0],
                    egui::SelectableLabel::new(
                        canvas_selected,
                        format!("🖥️ UI Canvas (Parent Container - {} elements)", ui_canvas.elements.len()),
                    ),
                );
                if canvas_row.clicked() {
                    self.selected_ui_element = Some(0);
                    self.selected_entity = None;
                }

                for panel in ui_canvas.elements.iter().filter(|element| element.kind == UiElementKind::Panel) {
                        let pid = panel.id;
                        let sel = self.selected_ui_element == Some(pid);
                        let label = format!("  🖼️ {} [Panel: {}x{}]", panel.name, panel.w as i32, panel.h as i32);
                        let row = ui.add_sized(
                            [ui.available_width(), 22.0],
                            egui::SelectableLabel::new(sel, label),
                        );
                        if row.clicked() {
                            self.selected_ui_element = Some(pid);
                            self.selected_entity = None;
                        }

                        for child in ui_canvas.elements.iter().filter(|element| element.parent_id == Some(pid)) {
                                let cid = child.id;
                                let c_sel = self.selected_ui_element == Some(cid);
                                let c_label = format!("    ↳ {} {} [{}]", child.kind.icon(), child.name, child.kind.label());
                                let c_row = ui.add_sized(
                                    [ui.available_width(), 21.0],
                                    egui::SelectableLabel::new(c_sel, c_label),
                                );
                                if c_row.clicked() {
                                    self.selected_ui_element = Some(cid);
                                    self.selected_entity = None;
                                }
                        }
                }

                for elem in ui_canvas.elements.iter().filter(|element| element.parent_id.is_none() && element.kind != UiElementKind::Panel) {
                        let eid = elem.id;
                        let sel = self.selected_ui_element == Some(eid);
                        let label = format!("  {} {} [{}]", elem.kind.icon(), elem.name, elem.kind.label());
                        let row = ui.add_sized(
                            [ui.available_width(), 22.0],
                            egui::SelectableLabel::new(sel, label),
                        );
                        if row.clicked() {
                            self.selected_ui_element = Some(eid);
                            self.selected_entity = None;
                        }
                }
            });

            // UI Canvas or Element Inspector
            let mut delete_ui_id = None;
            let mut duplicate_ui_id = None;
            if self.selected_ui_element == Some(0) {
                ui.separator();
                ui.heading("🖥️ UI Canvas Settings");
                ui.label(format!("Total UI Elements: {}", ui_canvas.elements.len()));
                ui.checkbox(&mut ui_canvas.enabled, "Enable UI Canvas (HUD)");
                ui.horizontal(|ui| {
                    if ui.button("Clear All UI").clicked() {
                        ui_canvas.elements.clear();
                        self.selected_ui_element = None;
                        self.scene_modified = true;
                    }
                    if ui.button("Reset Default HUD").clicked() {
                        *ui_canvas = UiCanvas::default();
                        self.scene_modified = true;
                    }
                });
            } else if let Some(elem_id) = self.selected_ui_element {
                let panel_options: Vec<(Option<u32>, String)> = std::iter::once((None, "None (Canvas Root)".to_string()))
                    .chain(
                        ui_canvas
                            .elements
                            .iter()
                            .filter(|e| e.kind == UiElementKind::Panel && e.id != elem_id)
                            .map(|e| (Some(e.id), format!("Panel: {}", e.name))),
                    )
                    .collect();

                if let Some(elem) = ui_canvas.find_by_id_mut(elem_id) {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.heading(format!("{} UI Inspector", elem.kind.icon()));
                        if ui.small_button("📋 Duplicate").clicked() {
                            duplicate_ui_id = Some(elem_id);
                        }
                        if ui.small_button("🗑️ Delete").clicked() {
                            delete_ui_id = Some(elem_id);
                        }
                    });

                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Name:");
                            if ui.text_edit_singleline(&mut elem.name).changed() {
                                self.scene_modified = true;
                            }
                            if ui.checkbox(&mut elem.visible, "Visible").changed() {
                                self.scene_modified = true;
                            }
                        });

                        ui.horizontal(|ui| {
                            ui.label("Parent Container:");
                            let current_label = panel_options
                                .iter()
                                .find(|(pid, _)| *pid == elem.parent_id)
                                .map(|(_, l)| l.as_str())
                                .unwrap_or("None");

                            egui::ComboBox::from_id_salt(format!("ui_parent_{}", elem_id))
                                .selected_text(current_label)
                                .show_ui(ui, |ui| {
                                    for (pid, label) in panel_options {
                                        if ui.selectable_label(elem.parent_id == pid, label).clicked() {
                                            elem.parent_id = pid;
                                            self.scene_modified = true;
                                        }
                                    }
                                });
                        });
                    });

                    ui.group(|ui| {
                        ui.label(egui::RichText::new("📐 Geometry & Layout").strong());
                        ui.horizontal(|ui| {
                            ui.label("Pos:");
                            if ui.add(egui::DragValue::new(&mut elem.x).speed(1.0).prefix("X: ")).changed() {
                                self.scene_modified = true;
                            }
                            if ui.add(egui::DragValue::new(&mut elem.y).speed(1.0).prefix("Y: ")).changed() {
                                self.scene_modified = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Size:");
                            if ui.add(egui::DragValue::new(&mut elem.w).range(10.0..=2000.0).speed(1.0).prefix("W: ")).changed() {
                                self.scene_modified = true;
                            }
                            if ui.add(egui::DragValue::new(&mut elem.h).range(8.0..=2000.0).speed(1.0).prefix("H: ")).changed() {
                                self.scene_modified = true;
                            }
                        });
                    });

                    ui.group(|ui| {
                        ui.label(egui::RichText::new("🔤 Typography & Content").strong());
                        ui.horizontal(|ui| {
                            ui.label("Text:");
                            if ui.text_edit_singleline(&mut elem.text).changed() {
                                self.scene_modified = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Font Size:");
                            if ui.add(egui::DragValue::new(&mut elem.font_size).range(8.0..=72.0).speed(0.5)).changed() {
                                self.scene_modified = true;
                            }
                            ui.label("Color:");
                            let mut c = [elem.text_color[0], elem.text_color[1], elem.text_color[2]];
                            if ui.color_edit_button_rgb(&mut c).changed() {
                                elem.text_color[0] = c[0];
                                elem.text_color[1] = c[1];
                                elem.text_color[2] = c[2];
                                self.scene_modified = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Align:");
                            if ui.selectable_label(elem.align == UiTextAlign::Left, "Left").clicked() {
                                elem.align = UiTextAlign::Left;
                                self.scene_modified = true;
                            }
                            if ui.selectable_label(elem.align == UiTextAlign::Center, "Center").clicked() {
                                elem.align = UiTextAlign::Center;
                                self.scene_modified = true;
                            }
                            if ui.selectable_label(elem.align == UiTextAlign::Right, "Right").clicked() {
                                elem.align = UiTextAlign::Right;
                                self.scene_modified = true;
                            }
                        });
                    });

                    ui.group(|ui| {
                        ui.label(egui::RichText::new("🎨 Style & Appearance").strong());
                        ui.horizontal(|ui| {
                            ui.label("Background:");
                            let mut bg = [elem.bg_color[0], elem.bg_color[1], elem.bg_color[2]];
                            if ui.color_edit_button_rgb(&mut bg).changed() {
                                elem.bg_color[0] = bg[0];
                                elem.bg_color[1] = bg[1];
                                elem.bg_color[2] = bg[2];
                                self.scene_modified = true;
                            }
                            ui.label("Border:");
                            let mut bd = [elem.border_color[0], elem.border_color[1], elem.border_color[2]];
                            if ui.color_edit_button_rgb(&mut bd).changed() {
                                elem.border_color[0] = bd[0];
                                elem.border_color[1] = bd[1];
                                elem.border_color[2] = bd[2];
                                self.scene_modified = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label("Border Width:");
                            if ui.add(egui::DragValue::new(&mut elem.border_width).range(0.0..=12.0).speed(0.2)).changed() {
                                self.scene_modified = true;
                            }
                            ui.label("Radius:");
                            if ui.add(egui::DragValue::new(&mut elem.corner_radius).range(0.0..=50.0).speed(0.5)).changed() {
                                self.scene_modified = true;
                            }
                        });
                    });

                    match elem.kind {
                        UiElementKind::Switch => {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new("⚡ Switch State").strong());
                                if ui.checkbox(&mut elem.is_on, "Is On / Checked").changed() {
                                    self.scene_modified = true;
                                }
                            });
                        }
                        UiElementKind::Slider => {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new("🎚️ Slider Range & Value").strong());
                                if ui.add(egui::Slider::new(&mut elem.value, elem.min_val..=elem.max_val).text("Value")).changed() {
                                    self.scene_modified = true;
                                }
                                ui.horizontal(|ui| {
                                    if ui.add(egui::DragValue::new(&mut elem.min_val).speed(0.1).prefix("Min: ")).changed() {
                                        self.scene_modified = true;
                                    }
                                    if ui.add(egui::DragValue::new(&mut elem.max_val).speed(0.1).prefix("Max: ")).changed() {
                                        self.scene_modified = true;
                                    }
                                });
                            });
                        }
                        _ => {}
                    }
                }
            }

            if let Some(id) = duplicate_ui_id {
                if let Some(new_id) = ui_canvas.duplicate(id) {
                    self.selected_ui_element = Some(new_id);
                    self.scene_modified = true;
                }
            }
            if let Some(id) = delete_ui_id {
                ui_canvas.remove(id);
                self.selected_ui_element = None;
                self.scene_modified = true;
            }
        });

        ui.separator();
        let mut delete_selected = false;
        if let Some(eid) = self.selected_entity {
            if let Some(meta) = scene.entities.get_mut(eid) {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut meta.active, "").changed() {
                        self.scene_modified = true;
                    }
                    if ui
                        .add(egui::TextEdit::singleline(&mut meta.name).desired_width(140.0))
                        .changed()
                    {
                        self.scene_modified = true;
                    }
                    if ui.small_button("Delete").clicked() {
                        delete_selected = true;
                    }
                });

                // This component configures destruction without replacing the source mesh.
                ui.separator();
                ui.strong("Destruction Mesh");
                let mut remove_destruction_mesh = false;
                if let Some(settings) = self.destruction_meshes.get_mut(&eid) {
                    let mut changed = false;
                    changed |= ui.checkbox(&mut settings.enabled, "Component Enabled").changed();
                    ui.label("Slice Plane (local space)");
                    ui.horizontal(|ui| {
                        ui.label("Normal:");
                        for axis in 0..3 {
                            changed |= ui.add(egui::DragValue::new(&mut settings.slice_normal[axis]).speed(0.02).range(-1.0..=1.0).prefix(["X ", "Y ", "Z "][axis])).changed();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Distance:");
                        changed |= ui.add(egui::DragValue::new(&mut settings.slice_distance).speed(0.05)).changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label("Fragment gap:");
                        changed |= ui.add(egui::DragValue::new(&mut settings.separation).speed(0.01).range(0.0..=2.0)).changed();
                    });
                    ui.horizontal(|ui| {
                        ui.label("Impulse:");
                        changed |= ui.add(egui::DragValue::new(&mut settings.impulse).speed(0.1).range(0.0..=100.0)).changed();
                        ui.label("Max fragments:");
                        changed |= ui.add(egui::DragValue::new(&mut settings.max_fragments).range(2..=512)).changed();
                    });
                    ui.small("Settings are saved with this entity. Start Play, then slice; generated fragments are removed on Stop.");
                    if ui.button("Slice Mesh (Play)").on_hover_text("Split this mesh during Play. Stop restores the original entity.").clicked() {
                        self.pending_destruction_slice = Some(eid);
                    }
                    remove_destruction_mesh = ui.small_button("Remove Destruction Mesh").clicked();
                    if changed {
                        self.scene_modified = true;
                    }
                } else if ui.button("＋ Attach Destruction Mesh").on_hover_text("Add destruction settings without changing this entity's mesh or transform.").clicked() {
                    self.destruction_meshes.insert(eid, SavedDestructionMesh::default());
                    self.scene_modified = true;
                }
                if remove_destruction_mesh {
                    self.destruction_meshes.remove(&eid);
                    self.scene_modified = true;
                }

                // Projectile launcher                // Projectile launcher is an optional component on any scene entity.
                ui.separator();
                ui.strong("Projectile Launcher");
                let mut remove_projectile_launcher = false;
                if let Some(launcher) = self.projectile_launchers.get_mut(&eid) {
                    let mut launcher_changed = false;
                    let selected_name = projectile_assets.iter()
                        .find(|asset| asset.id == launcher.projectile_asset_id)
                        .map(|asset| asset.name.as_str())
                        .unwrap_or("Missing projectile asset");
                    egui::ComboBox::from_id_salt(("projectile_launcher_asset", eid))
                        .selected_text(selected_name)
                        .show_ui(ui, |ui| {
                            for asset in projectile_assets {
                                launcher_changed |= ui.selectable_value(
                                    &mut launcher.projectile_asset_id,
                                    asset.id,
                                    &asset.name,
                                ).changed();
                            }
                        });
                    ui.horizontal(|ui| {
                        ui.label("Muzzle offset");
                        launcher_changed |= ui.add(egui::DragValue::new(&mut launcher.muzzle_offset[0]).speed(0.05).prefix("X ")).changed();
                        launcher_changed |= ui.add(egui::DragValue::new(&mut launcher.muzzle_offset[1]).speed(0.05).prefix("Y ")).changed();
                        launcher_changed |= ui.add(egui::DragValue::new(&mut launcher.muzzle_offset[2]).speed(0.05).prefix("Z ")).changed();
                    });
                    launcher_changed |= ui.checkbox(&mut launcher.prevent_fire, "Prevent controller auto-fire")
                        .on_hover_text("Stops automatic first-person click/touch firing. Visual Script Fire Projectile remains available.")
                        .changed();
                    ui.horizontal(|ui| {
                        ui.label("Fire interval");
                        launcher_changed |= ui.add(egui::DragValue::new(&mut launcher.fire_interval_sec).range(0.01..=30.0).suffix(" s")).changed();
                        if ui.small_button("Remove").clicked() {
                            remove_projectile_launcher = true;
                        }
                    });
                    if launcher_changed {
                        self.scene_modified = true;
                    }
                } else if projectile_assets.is_empty() {
                    ui.label(egui::RichText::new("No Projectile assets exist yet. Create one in Assets → Projectiles.").weak());
                } else {
                    // Choose the reusable asset as part of the attach action, rather than silently taking the first entry.
                    let mut selected_asset_id = *self.projectile_asset_selection.entry(eid).or_insert(projectile_assets[0].id);
                    if !projectile_assets.iter().any(|asset| asset.id == selected_asset_id) {
                        selected_asset_id = projectile_assets[0].id;
                    }
                    let mut attach_selected = false;
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("attach_projectile_asset", eid))
                            .selected_text(projectile_assets.iter().find(|asset| asset.id == selected_asset_id).map(|asset| asset.name.as_str()).unwrap_or("Select projectile"))
                            .show_ui(ui, |ui| {
                                for asset in projectile_assets {
                                    ui.selectable_value(&mut selected_asset_id, asset.id, &asset.name);
                                }
                            });
                        attach_selected = ui.button("＋ Attach").clicked();
                    });
                    self.projectile_asset_selection.insert(eid, selected_asset_id);
                    if attach_selected {
                        self.projectile_launchers.insert(eid, SavedProjectileLauncher {
                            projectile_asset_id: selected_asset_id,
                            ..SavedProjectileLauncher::default()
                        });
                        self.scene_modified = true;
                    }
                }
                if remove_projectile_launcher {
                    self.projectile_launchers.remove(&eid);
                    self.scene_modified = true;
                }

                // Create My Own Sub-Script / Open Sub-Script action
                ui.horizontal_wrapped(|ui| {
                    if let Some(ss) = sub_scripts.get(&eid) {
                        let btn_label = if ss.is_controller {
                            "🎮 Open Controller Sub-Script"
                        } else {
                            "📜 Open Sub-Script"
                        };
                        if ui.button(btn_label).clicked() {
                            self.pending_open_subscript = Some(eid);
                        }
                    } else {
                        if ui.button("➕ Create My Own Sub-Script").clicked() {
                            self.pending_create_subscript = Some(eid);
                        }
                    }
                });
            }

            if let Some(text) = scene.text_3d.get_mut(eid) {
                ui.separator();
                ui.strong("3D Text");
                let mut changed = ui.add(
                    egui::TextEdit::multiline(&mut text.text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                ).changed();
                ui.horizontal(|ui| {
                    ui.label("Cell size:");
                    changed |= ui.add(egui::DragValue::new(&mut text.cell_size).range(0.005..=2.0).speed(0.005)).changed();
                    ui.label("Depth:");
                    changed |= ui.add(egui::DragValue::new(&mut text.depth).range(0.005..=4.0).speed(0.005)).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Letter spacing:");
                    changed |= ui.add(egui::DragValue::new(&mut text.spacing).range(0.0..=2.0).speed(0.01)).changed();
                });
                if changed {
                    self.pending_text_3d_updates.push(eid);
                    self.scene_modified = true;
                }
            }

            if let Some(camera) = scene.scene_camera_mut(eid) {
                ui.separator();
                ui.strong("Scene Camera Target");
                let mut camera_changed = false;
                ui.horizontal(|ui| {
                    ui.label("Target:");
                    camera_changed |= ui.text_edit_singleline(&mut camera.target).changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Resolution:");
                    camera_changed |= ui.add(egui::DragValue::new(&mut camera.width).range(1..=8192).prefix("W ")).changed();
                    camera_changed |= ui.add(egui::DragValue::new(&mut camera.height).range(1..=8192).prefix("H ")).changed();
                });
                ui.horizontal(|ui| {
                    camera_changed |= ui.checkbox(&mut camera.enabled, "Enabled").changed();
                    let mut projection = camera.projection as u8;
                    egui::ComboBox::from_id_salt(("scene_camera_projection", eid))
                        .selected_text(match camera.projection {
                            ProjectionMode::Perspective => "Perspective",
                            ProjectionMode::Orthographic => "Orthographic",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut projection, ProjectionMode::Perspective as u8, "Perspective");
                            ui.selectable_value(&mut projection, ProjectionMode::Orthographic as u8, "Orthographic");
                        });
                    let next_projection = if projection == ProjectionMode::Orthographic as u8 {
                        ProjectionMode::Orthographic
                    } else {
                        ProjectionMode::Perspective
                    };
                    if next_projection != camera.projection {
                        camera.projection = next_projection;
                        camera_changed = true;
                    }
                });
                match camera.projection {
                    ProjectionMode::Perspective => {
                        let mut fov_degrees = camera.fov_y_rad.to_degrees();
                        ui.horizontal(|ui| {
                            ui.label("FOV:");
                            if ui.add(egui::DragValue::new(&mut fov_degrees).range(1.0..=179.0).suffix("°")).changed() {
                                camera.fov_y_rad = fov_degrees.to_radians();
                                camera_changed = true;
                            }
                        });
                    }
                    ProjectionMode::Orthographic => {
                        ui.horizontal(|ui| {
                            ui.label("Ortho height:");
                            camera_changed |= ui.add(egui::DragValue::new(&mut camera.ortho_height).range(0.01..=10000.0)).changed();
                        });
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Update:");
                    let current_update_mode = match &camera.update_mode {
                        CameraUpdateMode::EveryFrame => 0,
                        CameraUpdateMode::Interval { .. } => 1,
                        CameraUpdateMode::Manual => 2,
                    };
                    let mut update_mode = current_update_mode;
                    egui::ComboBox::from_id_salt(("scene_camera_update_mode", eid))
                        .selected_text(match update_mode {
                            1 => "Interval",
                            2 => "Manual",
                            _ => "Every frame",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut update_mode, 0, "Every frame");
                            ui.selectable_value(&mut update_mode, 1, "Interval");
                            ui.selectable_value(&mut update_mode, 2, "Manual");
                        });
                    if update_mode != current_update_mode {
                        camera.update_mode = match update_mode {
                            1 => CameraUpdateMode::Interval { seconds: 0.25 },
                            2 => CameraUpdateMode::Manual,
                            _ => CameraUpdateMode::EveryFrame,
                        };
                        camera_changed = true;
                    }
                });
                if let CameraUpdateMode::Interval { seconds } = &mut camera.update_mode {
                    ui.horizontal(|ui| {
                        ui.label("Interval:");
                        camera_changed |= ui.add(egui::DragValue::new(seconds).range(0.01..=60.0).suffix(" s")).changed();
                    });
                }
                if camera_changed {
                    self.scene_modified = true;
                }
            }

            if let Some(mut tr) = scene.transforms.local(eid) {
                ui.label("Transform");
                let mut changed = false;
                ui.horizontal(|ui| {
                    ui.label("Pos:");
                    changed |= ui
                        .add(egui::DragValue::new(&mut tr.translation.x).speed(0.1))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(&mut tr.translation.y).speed(0.1))
                        .changed();
                    changed |= ui
                        .add(egui::DragValue::new(&mut tr.translation.z).speed(0.1))
                        .changed();
                });

                let (rx, ry, rz) = tr.rotation.to_euler(EulerRot::XYZ);
                let mut deg = [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()];
                let mut rot_changed = false;
                ui.horizontal(|ui| {
                    ui.label("Rot:");
                    rot_changed |= ui
                        .add(egui::DragValue::new(&mut deg[0]).speed(1.0).suffix("°"))
                        .changed();
                    rot_changed |= ui
                        .add(egui::DragValue::new(&mut deg[1]).speed(1.0).suffix("°"))
                        .changed();
                    rot_changed |= ui
                        .add(egui::DragValue::new(&mut deg[2]).speed(1.0).suffix("°"))
                        .changed();
                });
                if rot_changed {
                    tr.rotation = Quat::from_euler(
                        EulerRot::XYZ,
                        deg[0].to_radians(),
                        deg[1].to_radians(),
                        deg[2].to_radians(),
                    );
                    changed = true;
                }

                ui.horizontal(|ui| {
                    ui.label("Scl:");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut tr.scale.x)
                                .speed(0.05)
                                .range(0.05..=100.0),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut tr.scale.y)
                                .speed(0.05)
                                .range(0.05..=100.0),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut tr.scale.z)
                                .speed(0.05)
                                .range(0.05..=100.0),
                        )
                        .changed();
                });

                if changed {
                    scene.transforms.set_local(eid, tr);
                    if physics.has_body(eid) {
                        physics.sync_body_transform(eid, tr);
                    }
                    self.scene_modified = true;
                }

                let material_count = scene
                    .instances
                    .iter()
                    .filter(|instance| instance.entity == eid)
                    .count();
                ui.separator();
                let mut material_changed = false;
                egui::CollapsingHeader::new("Material")
                    .default_open(true)
                    .show(ui, |ui| {
                        if material_count == 0 {
                            ui.weak("No mesh is attached to this object.");
                        } else {
                            if material_count > 1 {
                                ui.small("Materials are assigned per mesh.");
                            }
                            for (index, instance) in scene.instances.iter().filter(|instance| instance.entity == eid).enumerate() {
                                let material_id = instance.material;
                                if material_count > 1 {
                                    ui.label(format!("Mesh {} Material", index + 1));
                                }
                                let selected_asset = self.material_assets.get(&(eid, material_id));
                                let selected_label = selected_asset.map_or("Inline material", String::as_str);
                                ui.horizontal(|ui| {
                                    let combo_width = (ui.available_width() - 4.0).max(150.0);
                                    egui::ComboBox::from_id_salt(("material_asset_picker", eid, index))
                                        .selected_text(compact_asset_label(selected_label))
                                        .width(combo_width)
                                        .show_ui(ui, |ui| {
                                            let popup_width = ui.available_width().max(230.0);
                                            ui.set_min_width(popup_width);
                                            ui.set_max_width(popup_width);
                                            if ui.add_sized([ui.available_width(), 22.0], egui::SelectableLabel::new(selected_asset.is_none(), "Inline material")).clicked() {
                                                self.pending_material_assignments.push((eid, material_id, String::new()));
                                            }
                                            for entry in assets.entries.iter().filter(|entry| entry.kind == AssetKind::Material) {
                                                let row_width = ui.available_width();
                                                if ui.add_sized([row_width, 22.0], egui::SelectableLabel::new(selected_asset.map(String::as_str) == Some(entry.rel_path.as_str()), compact_asset_label(&entry.rel_path))).on_hover_text(&entry.rel_path).clicked() {
                                                    self.pending_material_assignments.push((eid, material_id, entry.rel_path.clone()));
                                                }
                                            }
                                        });
                                });
                                material_changed |=
                                    draw_material_controls(
                                        ui, renderer, rhi, material_id,
                                        self.material_textures.entry(material_id).or_default(),
                                        assets,
                                    );
                                if let Some(asset_path) = selected_asset.map(String::as_str) {
                                    if ui.small_button("Edit Shader Graph").clicked() {
                                        self.pending_open_material_graph = Some(asset_path.to_owned());
                                    }
                                } else if ui.small_button("Create Material Asset").clicked()
                                    && !self.pending_create_material_assets.contains(&(eid, material_id))
                                {
                                    self.pending_create_material_assets.push((eid, material_id));
                                }
                                if material_count > 1 && index + 1 < material_count {
                                    ui.separator();
                                }
                            }
                        }
                    });
                if material_changed {
                    sync_material_texture_atlas(renderer, rhi, &self.material_textures, assets);
                    for material_id in scene.instances.iter().filter(|instance| instance.entity == eid).map(|instance| instance.material) {
                        if !self.pending_material_edits.contains(&material_id) {
                            self.pending_material_edits.push(material_id);
                        }
                    }
                    self.scene_modified = true;
                }

                let mut soft_body_changed = false;
                let mut remove_soft_body = false;
                if let Some(settings) = self.soft_body_settings.get_mut(&eid) {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label("XPBD Cloth / Soft Body Component");
                    soft_body_changed |= ui.checkbox(&mut settings.enabled, "Simulation Enabled").changed();
                    ui.horizontal_wrapped(|ui| {
                        soft_body_changed |= ui.selectable_value(&mut settings.kind, SoftBodyKind::Cloth, "Cloth").changed();
                        soft_body_changed |= ui.selectable_value(&mut settings.kind, SoftBodyKind::VolumetricGel, "Soft Body").changed();
                    });
                    soft_body_changed |= ui.add(egui::Slider::new(&mut settings.compliance, 0.0..=0.01).text("Compliance")).changed();
                    if settings.kind == SoftBodyKind::VolumetricGel {
                        soft_body_changed |= ui.add(egui::Slider::new(&mut settings.volume_stiffness, 0.0..=1.0).text("Volume Stiffness")).changed();
                    }
                    soft_body_changed |= ui.add(egui::Slider::new(&mut settings.damping, 0.0..=1.0).text("Damping")).changed();
                    soft_body_changed |= ui.add(egui::Slider::new(&mut settings.floor_y, -20.0..=20.0).text("Floor Y")).changed();
                    soft_body_changed |= ui.add(egui::Slider::new(&mut settings.restitution, 0.0..=1.0).text("Restitution")).changed();
                    soft_body_changed |= ui.add(egui::Slider::new(&mut settings.friction, 0.0..=1.0).text("Friction")).changed();
                    ui.horizontal(|ui| {
                        ui.label("Wind:");
                        for axis in 0..3 {
                            soft_body_changed |= ui.add(egui::DragValue::new(&mut settings.wind[axis]).speed(0.1).range(-30.0..=30.0)).changed();
                        }
                    });
                    if settings.kind == SoftBodyKind::Cloth {
                        soft_body_changed |= ui.checkbox(&mut settings.pin_top_row, "Pin Top Row").changed();
                        soft_body_changed |= ui.checkbox(&mut settings.pin_top_corners, "Pin Top Corners").changed();
                        if settings.pin_top_corners {
                            soft_body_changed |= ui.add(egui::Slider::new(&mut settings.corner_span_ratio, 0.0..=1.0).text("Corner Span")).changed();
                        }
                        if settings.pin_top_row {
                            soft_body_changed |= ui.add(egui::Slider::new(&mut settings.pin_tolerance, 0.001..=0.5).text("Pin Tolerance")).changed();
                        }
                    }
                    let mut pin_text = settings.pinned_particle_indices.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
                    ui.label("Pinned particle indices (comma separated)");
                    if ui.text_edit_singleline(&mut pin_text).changed() {
                        settings.pinned_particle_indices = pin_text.split(',')
                            .filter_map(|value| value.trim().parse::<u32>().ok())
                            .collect();
                        soft_body_changed = true;
                    }
                    if ui.button("Remove XPBD Component").clicked() {
                        remove_soft_body = true;
                    }
                }
                if soft_body_changed {
                    self.pending_soft_body_updates.push(eid);
                    self.scene_modified = true;
                }
                if remove_soft_body {
                    self.pending_remove_soft_body = Some(eid);
                    self.scene_modified = true;
                }

                let mut fluid_changed = false;
                let mut remove_fluid = false;
                if let Some(settings) = fluid_settings.get_mut(&eid) {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label("GPU Fluid Simulation (SPH)");
                    fluid_changed |= ui.checkbox(&mut settings.enabled, "Simulation Enabled").changed();
                    fluid_changed |= ui.add(egui::Slider::new(&mut settings.pressure_stiffness, 0.0..=20.0).text("Pressure Stiffness")).changed();
                    fluid_changed |= ui.add(egui::Slider::new(&mut settings.viscosity, 0.0..=2.0).text("Viscosity")).changed();
                    fluid_changed |= ui.add(egui::Slider::new(&mut settings.smoothing_radius, 0.3..=1.2).text("Smoothing Radius")).changed();
                    fluid_changed |= ui.add(egui::Slider::new(&mut settings.particle_radius, 0.02..=0.12).text("Particle Radius")).changed();
                    ui.horizontal(|ui| {
                        ui.label("Gravity Y:");
                        fluid_changed |= ui.add(egui::DragValue::new(&mut settings.gravity[1]).speed(0.1).range(-30.0..=0.0)).changed();
                    });
                    fluid_changed |= ui.add(egui::Slider::new(&mut settings.fixed_time_step, 0.004..=0.033).text("Fixed Time Step")).changed();
                    fluid_changed |= ui.add(egui::Slider::new(&mut settings.max_substeps, 1..=8).text("Max Substeps")).changed();
                    if ui.button("Remove Fluid Simulation Component").clicked() {
                        remove_fluid = true;
                    }
                }
                if fluid_changed {
                    self.pending_fluid_updates.push(eid);
                    self.scene_modified = true;
                }
                if remove_fluid {
                    self.pending_remove_fluid = Some(eid);
                    self.scene_modified = true;
                }

                if physics.has_body(eid) {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    let cur_motion = physics.motion_type(eid).unwrap_or(MotionType::Static);
                    let mode_label = match cur_motion {
                        MotionType::Static => "Static",
                        MotionType::Kinematic => "Kinematic",
                        MotionType::Dynamic => "RigidBody (Dynamic)",
                    };
                    ui.label(format!("Real Physics Mode: {mode_label}"));
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(
                                cur_motion == MotionType::Kinematic,
                                "Switch to Kinematic",
                            )
                            .clicked()
                        {
                            physics.switch_to_kinematic(eid);
                            self.scene_modified = true;
                        }
                        if ui
                            .selectable_label(
                                cur_motion == MotionType::Dynamic,
                                "Switch to RigidBody",
                            )
                            .clicked()
                        {
                            physics.set_body_transform(eid, tr.translation, tr.rotation);
                            physics.switch_to_rigidbody(eid);
                            self.scene_modified = true;
                        }
                        if ui
                            .selectable_label(cur_motion == MotionType::Static, "Static")
                            .clicked()
                        {
                            physics.set_body_transform(eid, tr.translation, tr.rotation);
                            physics.switch_to_static(eid);
                            self.scene_modified = true;
                        }
                    });
                    if ui.button("Apply Jolt Impulse (+Y)").clicked() {
                        physics.apply_impulse(eid, Vec3::new(0.0, 9.5, 0.0));
                        if let Some(slot) = scene.transforms.slot_of(eid) {
                            net.send_packet(&ReplicationPacket::ApplyImpulseRpc {
                                entity_slot: slot as u32,
                                impulse: [0.0, 9.5, 0.0],
                            });
                        }
                    }
                }
            }



            if scene.water_entity == Some(eid) {
                if let Some(water) = scene.water.as_mut() {
                    ui.separator();
                    ui.label("Planar Water Component");
                    let mut wc = false;
                    wc |= ui
                        .add(egui::Slider::new(&mut water.size, 8.0..=300.0).text("Size"))
                        .changed();
                    wc |= ui
                        .add(egui::Slider::new(&mut water.wave_scale, 0.02..=2.0).text("Wave Scale"))
                        .changed();
                    wc |= ui
                        .add(egui::Slider::new(&mut water.wave_speed, 0.0..=4.0).text("Wave Speed"))
                        .changed();
                    wc |= ui
                        .add(egui::Slider::new(&mut water.distortion, 0.0..=0.25).text("Distortion"))
                        .changed();
                    if wc {
                        self.scene_modified = true;
                    }
                }
            }

            if let Some(light) = scene.light_mut(eid) {
                ui.separator();
                ui.label("Light Component");
                let mut lc = false;
                ui.horizontal_wrapped(|ui| {
                    lc |= ui
                        .selectable_value(&mut light.kind, LightKind::Directional, "Directional")
                        .changed();
                    lc |= ui
                        .selectable_value(&mut light.kind, LightKind::Point, "Point")
                        .changed();
                    lc |= ui
                        .selectable_value(&mut light.kind, LightKind::Spot, "Spot")
                        .changed();
                });
                let mut rgb = [light.color.x, light.color.y, light.color.z];
                ui.horizontal(|ui| {
                    ui.label("Color:");
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        light.color = Vec3::from_array(rgb);
                        lc = true;
                    }
                });
                lc |= ui
                    .add(egui::Slider::new(&mut light.intensity, 0.0..=30.0).text("Intensity"))
                    .changed();
                if light.kind != LightKind::Directional {
                    lc |= ui
                        .add(egui::Slider::new(&mut light.range, 1.0..=150.0).text("Range"))
                        .changed();
                }
                if light.kind == LightKind::Spot {
                    lc |= ui
                        .add(
                            egui::Slider::new(&mut light.inner_cone_cos, 0.5..=0.99)
                                .text("Inner Cone"),
                        )
                        .changed();
                    lc |= ui
                        .add(
                            egui::Slider::new(&mut light.outer_cone_cos, 0.2..=0.98)
                                .text("Outer Cone"),
                        )
                        .changed();
                }
                lc |= ui
                    .add(
                        egui::Slider::new(&mut light.volumetric_scattering, 0.0..=1.5)
                            .text("Volumetric"),
                    )
                    .changed();
                lc |= ui
                    .checkbox(&mut light.casts_shadows, "Casts Shadows")
                    .changed();
                if lc {
                    self.scene_modified = true;
                }
            }

            if let Some(inst) = scene.instances.iter_mut().find(|i| i.entity == eid) {
                ui.separator();
                ui.label("GPU Vertex Anim & MorphTo");
                let mut ac = false;
                ui.horizontal_wrapped(|ui| {
                    ac |= ui
                        .selectable_value(&mut inst.vertex_anim.mode, VertexAnimMode::None, "None")
                        .changed();
                    ac |= ui
                        .selectable_value(&mut inst.vertex_anim.mode, VertexAnimMode::Wave, "Wave")
                        .changed();
                    ac |= ui
                        .selectable_value(
                            &mut inst.vertex_anim.mode,
                            VertexAnimMode::Tornado,
                            "Tornado",
                        )
                        .changed();
                    ac |= ui
                        .selectable_value(&mut inst.vertex_anim.mode, VertexAnimMode::Pulse, "Pulse")
                        .changed();
                    ac |= ui
                        .selectable_value(
                            &mut inst.vertex_anim.mode,
                            VertexAnimMode::FlagFlutter,
                            "Flag",
                        )
                        .changed();
                    if inst.vertex_anim.morph_base_vertex >= 0 {
                        ac |= ui
                            .selectable_value(
                                &mut inst.vertex_anim.mode,
                                VertexAnimMode::MorphTarget,
                                "MorphTo",
                            )
                            .changed();
                    }
                });
                if inst.vertex_anim.mode != VertexAnimMode::None {
                    ac |= ui
                        .add(egui::Slider::new(&mut inst.vertex_anim.speed, 0.0..=8.0).text("Speed"))
                        .changed();
                    ac |= ui
                        .add(
                            egui::Slider::new(&mut inst.vertex_anim.amplitude, 0.0..=1.5)
                                .text("Amp"),
                        )
                        .changed();
                    ac |= ui
                        .add(
                            egui::Slider::new(&mut inst.vertex_anim.frequency, 0.2..=8.0)
                                .text("Freq"),
                        )
                        .changed();
                }
                if inst.vertex_anim.morph_base_vertex >= 0 {
                    ac |= ui
                        .add(
                            egui::Slider::new(&mut inst.vertex_anim.morph_weight, 0.0..=1.0)
                                .text("MorphTo Weight"),
                        )
                        .changed();
                }
                if ac {
                    self.scene_modified = true;
                }
            }

            if let Some(splat_inst) = scene.splat_instances.iter_mut().find(|s| s.entity == eid) {
                ui.separator();
                ui.label("3D Gaussian Splat Cloud");
                let mut sc = false;
                sc |= ui.checkbox(&mut splat_inst.visible, "Visible").changed();
                sc |= ui
                    .add(
                        egui::Slider::new(&mut splat_inst.splat_scale, 0.05..=5.0)
                            .text("Splat Scale"),
                    )
                    .changed();
                sc |= ui
                    .add(
                        egui::Slider::new(&mut splat_inst.opacity_scale, 0.0..=2.0)
                            .text("Opacity"),
                    )
                    .changed();
                if sc {
                    self.scene_modified = true;
                }
            }

            if let Some(slot) = scene.transforms.slot_of(eid) {
                let slot_u32 = slot as u32;
                let mut mask = net.entity_sync_mask(slot_u32);
                let prev_mask = mask;
                ui.separator();
                ui.label("Network Replication Channels (20 Hz)");
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(
                            mask.contains(NetEmitMask::POS_AND_ROT),
                            "Full Pos+Rot",
                        )
                        .clicked()
                    {
                        mask = mask.with(
                            NetEmitMask::POS_AND_ROT,
                            !mask.contains(NetEmitMask::POS_AND_ROT),
                        );
                    }
                    if ui.button("All").clicked() {
                        mask = NetEmitMask::ALL;
                    }
                    if ui.button("Clear").clicked() {
                        mask = NetEmitMask::NONE;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let mut p = mask.contains(NetEmitMask::POSITION);
                    let mut r = mask.contains(NetEmitMask::ROTATION);
                    let mut s = mask.contains(NetEmitMask::SCALE);
                    let mut a = mask.contains(NetEmitMask::VERTEX_ANIM);
                    let mut sp = mask.contains(NetEmitMask::SPRITE_ANIM);
                    let mut m = mask.contains(NetEmitMask::MATERIAL);
                    if ui.checkbox(&mut p, "Pos").changed() {
                        mask = mask.with(NetEmitMask::POSITION, p);
                    }
                    if ui.checkbox(&mut r, "Rot").changed() {
                        mask = mask.with(NetEmitMask::ROTATION, r);
                    }
                    if ui.checkbox(&mut s, "Scale").changed() {
                        mask = mask.with(NetEmitMask::SCALE, s);
                    }
                    if ui.checkbox(&mut a, "Anim").changed() {
                        mask = mask.with(NetEmitMask::VERTEX_ANIM, a);
                    }
                    if ui.checkbox(&mut sp, "Sprite").changed() {
                        mask = mask.with(NetEmitMask::SPRITE_ANIM, sp);
                    }
                    if ui.checkbox(&mut m, "Material").changed() {
                        mask = mask.with(NetEmitMask::MATERIAL, m);
                    }
                });
                if mask != prev_mask {
                    net.set_entity_sync(slot_u32, mask, 20.0);
                    self.scene_modified = true;
                }
            }

            if delete_selected {
                self.pending_delete_entity = Some(eid);
            }
        }

        ui.separator();
        ui.heading("Multiplayer Session");
        ui.label(format!("Client transport: {}", if net.is_connected() { "Connected" } else { "Disconnected / waiting for match" }));
        ui.label(format!("Physics: {}", physics.backend_name()));
        ui.label("WebSocket Server URL");
        ui.text_edit_singleline(&mut self.signal_url);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.use_matchmaking, false, "Direct Room");
            ui.selectable_value(&mut self.use_matchmaking, true, "Matchmaking");
        });
        if self.use_matchmaking {
            ui.horizontal(|ui| {
                ui.label("Queue");
                ui.text_edit_singleline(&mut self.matchmaking_queue);
            });
            ui.horizontal(|ui| {
                ui.label("Region");
                ui.text_edit_singleline(&mut self.matchmaking_region);
            });
            ui.add(egui::Slider::new(&mut self.matchmaking_max_players, 2..=16).text("Players per match"));
        } else {
            ui.label("Room");
            ui.text_edit_singleline(&mut self.room_name);
        }
        ui.horizontal(|ui| {
            if ui.button(if self.use_matchmaking { "Find Match" } else { "Join Room" }).clicked() {
                if self.use_matchmaking {
                    net.connect_matchmaking(
                        &self.signal_url,
                        &self.matchmaking_queue,
                        &self.matchmaking_region,
                        self.matchmaking_max_players,
                    );
                } else {
                    net.connect(&self.signal_url, &self.room_name);
                }
            }
            ui.label(format!("Peers: {}", net.connected_peers()));
        });
    }
}
