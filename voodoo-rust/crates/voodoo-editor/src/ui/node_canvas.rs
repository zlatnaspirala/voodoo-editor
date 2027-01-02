use crate::assets::{AssetEntry, AssetKind, AssetRegistry};
use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use std::collections::HashMap;
use voodoo_graph::{
    CompiledProgram, NodeGraph, NodeId, PinDef, PinDefault, PinType, ScriptNodeCategory, ScriptNodeKind,
    ScriptValue, ScriptVariable, ScriptVariableType,
    ShaderNodeKind, WgslValidationReport, add_script_node, add_shader_node,
    add_script_variable_nodes, compile_shader_graph_wgsl, compile_visual_script,
    compile_visual_script_with_variables, default_material_shader_graph, script_variable_pin,
    demo_shader_graph, demo_visual_script,
    script_node_catalog, script_node_category, script_node_spec, shader_node_catalog,
    shader_node_spec, validate_wgsl,
};

fn node_width(title: &str, inputs: &[voodoo_graph::PinDef], outputs: &[voodoo_graph::PinDef]) -> f32 {
    let lower = title.to_ascii_lowercase();
    if lower.contains("assets/") || lower.contains("asset") || lower.contains("terrain json") {
        return 300.0;
    }

    // The explosion node has a Vec3 editor plus several numeric inputs and two outputs.
    // Give it a little extra room so the last input editor cannot collide with output pins.
    if lower.contains("volumetric explosion") {
        return 340.0;
    }

    let title_width = title.chars().count() as f32 * 6.6 + 28.0;
    let input_label_width = inputs
        .iter()
        .map(|pin| pin.name.chars().count() as f32 * 5.8)
        .fold(0.0, f32::max);
    let output_label_width = outputs
        .iter()
        .map(|pin| pin.name.chars().count() as f32 * 5.8)
        .fold(0.0, f32::max);
    let pin_labels_width = input_label_width + output_label_width + 28.0;

    let has_vector_editor = inputs.iter().any(|pin| {
        matches!(
            &pin.default_value,
            PinDefault::Vec2(_) | PinDefault::Vec3(_) | PinDefault::Vec4(_)
        )
    });
    let has_text_editor = inputs
        .iter()
        .any(|pin| matches!(&pin.default_value, PinDefault::String(_)));
    let editor_width = if has_vector_editor {
        220.0
    } else if has_text_editor {
        214.0
    } else if inputs.iter().any(|pin| pin.default_value != PinDefault::None) {
        176.0
    } else {
        0.0
    };

    title_width.max(pin_labels_width).max(editor_width).clamp(142.0, 300.0)
}
const HEADER_H: f32 = 24.0;
const ROW_H: f32 = 23.0;

fn compact_asset_label(path: &str) -> String {
    const MAX_CHARS: usize = 24;
    let mut chars = path.chars();
    let shortened: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.next().is_some() { format!("{shortened}…") } else { shortened }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphEditorTab {
    ShaderNodes,
    VisualScript,
}

pub struct NodeCanvasState {
    pub active_tab: GraphEditorTab,
    pub shader_graph: NodeGraph<ShaderNodeKind>,
    pub script_graph: NodeGraph<ScriptNodeKind>,
    pub script_variables: Vec<ScriptVariable>,
    pub next_script_variable_id: u64,
    object_json_drafts: HashMap<u64, String>,
    pub validation: WgslValidationReport,
    pub compiled_script: CompiledProgram,
    pub script_running: bool,
    pub play_requested: bool,
    pub stop_requested: bool,
    pub script_status: String,
    pub pan: Vec2,
    pub zoom: f32,
    pub show_wgsl_source: bool,
    pending_output_pin: Option<(NodeId, usize)>,
    add_shader_idx: usize,
    script_category: ScriptNodeCategory,
    add_script_kind: ScriptNodeKind,
    selected_asset_idx: usize,
    selected_node: Option<NodeId>,
    context_menu_search: String,
    context_menu_graph_pos: Option<[f32; 2]>,
    pub modified: bool,
    /// Active material asset being edited in the shader canvas, if any.
    pub editing_material_asset: Option<String>,
    /// Keeps the project-level graph untouched while a material graph is open.
    project_shader_graph_backup: Option<NodeGraph<ShaderNodeKind>>,
    connected_inputs_scratch: Vec<bool>,
    /// A material selected in the hierarchy-aware shader toolbar; applied by the app
    /// only after the currently edited graph has been saved.
    pub pending_material_graph_switch: Option<String>,
    pub pending_close_material_graph: bool,
    pub material_graph_auto_follow_paused: bool,
    material_context_entity: Option<String>,
}

impl Default for NodeCanvasState {
    fn default() -> Self {
        let shader_graph = demo_shader_graph();
        let wgsl = compile_shader_graph_wgsl(&shader_graph).unwrap_or_default();
        let validation = validate_wgsl(&wgsl);
        let script_graph = demo_visual_script();
        let compiled_script = compile_visual_script(&script_graph).unwrap_or_default();

        Self {
            active_tab: GraphEditorTab::VisualScript,
            shader_graph,
            script_graph,
            script_variables: Vec::new(),
            next_script_variable_id: 1,
            object_json_drafts: HashMap::new(),
            validation,
            compiled_script,
            script_running: false,
            play_requested: false,
            stop_requested: false,
            script_status: String::new(),
            pan: Vec2::new(20.0, 16.0),
            zoom: 1.0,
            show_wgsl_source: false,
            pending_output_pin: None,
            add_shader_idx: 0,
            script_category: ScriptNodeCategory::All,
            add_script_kind: ScriptNodeKind::AddMesh,
            selected_asset_idx: 0,
            selected_node: None,
            context_menu_search: String::new(),
            context_menu_graph_pos: None,
            modified: false,
            editing_material_asset: None,
            project_shader_graph_backup: None,
            connected_inputs_scratch: Vec::new(),
            pending_material_graph_switch: None,
            pending_close_material_graph: false,
            material_graph_auto_follow_paused: false,
            material_context_entity: None,
        }
    }
}

impl NodeCanvasState {
    pub fn begin_material_graph_edit(
        &mut self,
        asset_path: String,
        graph: Option<NodeGraph<ShaderNodeKind>>,
    ) {
        if self.editing_material_asset.is_none() {
            self.project_shader_graph_backup = Some(self.shader_graph.clone());
        }
        self.editing_material_asset = Some(asset_path);
        self.shader_graph = graph.unwrap_or_else(default_material_shader_graph);
        self.active_tab = GraphEditorTab::ShaderNodes;
        self.selected_node = None;
        self.pending_output_pin = None;
        self.recompile_shader();
        self.modified = false;
    }

    pub fn end_material_graph_edit(&mut self) {
        if self.editing_material_asset.take().is_some() {
            if let Some(project_graph) = self.project_shader_graph_backup.take() {
                self.shader_graph = project_graph;
            }
            self.selected_node = None;
            self.pending_output_pin = None;
            self.recompile_shader();
            self.modified = false;
        }
    }

    pub fn project_shader_graph(&self) -> &NodeGraph<ShaderNodeKind> {
        self.project_shader_graph_backup.as_ref().unwrap_or(&self.shader_graph)
    }

    pub fn set_script_graph(&mut self, graph: NodeGraph<ScriptNodeKind>) {
        self.script_graph = graph;
        self.selected_node = None;
        self.pending_output_pin = None;
        self.recompile_script();
    }

    pub fn set_script_variables(&mut self, variables: Vec<ScriptVariable>, next_id: u64) {
        self.script_variables = variables;
        let minimum_next_id = self.script_variables.iter()
            .map(|variable| variable.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.next_script_variable_id = next_id.max(minimum_next_id).max(1);
        self.object_json_drafts.clear();
        self.recompile_script();
    }

    pub fn set_shader_graph(&mut self, graph: NodeGraph<ShaderNodeKind>) {
        self.end_material_graph_edit();
        self.shader_graph = graph;
        self.selected_node = None;
        self.pending_output_pin = None;
        self.recompile_shader();
    }

    pub fn recompile_shader(&mut self) {
        match compile_shader_graph_wgsl(&self.shader_graph) {
            Ok(wgsl) => self.validation = validate_wgsl(&wgsl),
            Err(err) => {
                self.validation = WgslValidationReport {
                    valid: false,
                    error: Some(err.to_string()),
                    wgsl_source: String::new(),
                }
            }
        }
    }

    fn sync_script_variable_nodes(&mut self) {
        for node in &mut self.script_graph.nodes {
            match node.kind {
                ScriptNodeKind::GetVariable(id) => {
                    if let Some(variable) = self.script_variables.iter().find(|variable| variable.id == id) {
                        let (pin_type, _) = script_variable_pin(variable);
                        let value_pin_name = if variable.ty == ScriptVariableType::Object { "json" } else { "value" };
                        node.title = format!("Get {}", variable.name);
                        node.outputs = vec![PinDef::output(value_pin_name, pin_type)];
                    }
                }
                ScriptNodeKind::SetVariable(id) => {
                    if let Some(variable) = self.script_variables.iter().find(|variable| variable.id == id) {
                        let (pin_type, variable_default) = script_variable_pin(variable);
                        let value_pin_name = if variable.ty == ScriptVariableType::Object { "json" } else { "value" };
                        // A Set node owns its editable fallback value. Preserve it across
                        // recompiles/renames; only reset it when the variable's pin type changes.
                        let node_default = node.inputs.get(1)
                            .filter(|pin| pin.ty == pin_type)
                            .map(|pin| pin.default_value.clone())
                            .unwrap_or(variable_default);
                        node.title = format!("Set {}", variable.name);
                        node.inputs = vec![
                            PinDef::input_exec("exec"),
                            PinDef::input(value_pin_name, pin_type, node_default),
                        ];
                    }
                }
                _ => {}
            }
        }
        let nodes = &self.script_graph.nodes;
        self.script_graph.edges.retain(|edge| {
            let output_type = nodes.iter().find(|node| node.id == edge.from_node)
                .and_then(|node| node.outputs.get(edge.from_pin)).map(|pin| pin.ty);
            let input_type = nodes.iter().find(|node| node.id == edge.to_node)
                .and_then(|node| node.inputs.get(edge.to_pin)).map(|pin| pin.ty);
            output_type.is_some() && output_type == input_type
        });
    }

    pub fn recompile_script(&mut self) -> bool {
        self.sync_script_variable_nodes();
        match compile_visual_script_with_variables(&self.script_graph, &self.script_variables) {
            Ok(prog) => {
                self.compiled_script = prog;
                self.script_status = "Compiled successfully".into();
                true
            }
            Err(err) => {
                self.script_status = format!("Compile error: {err}");
                false
            }
        }
    }

    fn draw_visual_script_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        assets: &AssetRegistry,
        allow_rescan: bool,
        allow_vm_controls: bool,
    ) -> bool {
        let mut rescan_clicked = false;
        egui::ComboBox::from_id_salt(if allow_vm_controls {
            "script_cat_cb"
        } else {
            "subscript_cat_cb"
        })
        .selected_text(self.script_category.label())
        .show_ui(ui, |ui| {
            for &cat in ScriptNodeCategory::all() {
                if ui
                    .selectable_value(&mut self.script_category, cat, cat.label())
                    .clicked()
                {
                    if let Some(&first) = script_node_catalog().iter().find(|&&k| {
                        cat == ScriptNodeCategory::All || script_node_category(k) == cat
                    }) {
                        self.add_script_kind = first;
                    }
                }
            }
        });

        let cur_name = match self.add_script_kind {
            ScriptNodeKind::GetVariable(id) => self.script_variables.iter().find(|variable| variable.id == id).map(|variable| format!("Get {}", variable.name)).unwrap_or_else(|| "Get Missing Variable".into()),
            ScriptNodeKind::SetVariable(id) => self.script_variables.iter().find(|variable| variable.id == id).map(|variable| format!("Set {}", variable.name)).unwrap_or_else(|| "Set Missing Variable".into()),
            kind => script_node_spec(kind).0.to_owned(),
        };
        egui::ComboBox::from_id_salt(if allow_vm_controls {
            "add_script_node_cb"
        } else {
            "add_subscript_node_cb"
        })
        .selected_text(cur_name)
        .show_ui(ui, |ui| {
            for &kind in script_node_catalog() {
                if self.script_category != ScriptNodeCategory::All
                    && script_node_category(kind) != self.script_category
                {
                    continue;
                }
                let (name, _, _) = script_node_spec(kind);
                ui.selectable_value(&mut self.add_script_kind, kind, name);
            }
            if allow_vm_controls && matches!(self.script_category, ScriptNodeCategory::All | ScriptNodeCategory::Variables) {
                for variable in &self.script_variables {
                    ui.selectable_value(&mut self.add_script_kind, ScriptNodeKind::GetVariable(variable.id), format!("Get {}", variable.name));
                    ui.selectable_value(&mut self.add_script_kind, ScriptNodeKind::SetVariable(variable.id), format!("Set {}", variable.name));
                }
            }
        });

        if ui.button("+ Add Node").clicked() {
            let offset = self.script_graph.nodes.len() as f32 * 24.0;
            let pos = [200.0 + (offset % 320.0), 60.0 + (offset % 180.0)];
            match self.add_script_kind {
                ScriptNodeKind::GetVariable(id) | ScriptNodeKind::SetVariable(id) => {
                    if let Some(variable) = self.script_variables.iter().find(|variable| variable.id == id).cloned() {
                        add_script_variable_nodes(&mut self.script_graph, &variable, pos);
                    }
                }
                kind => { add_script_node(&mut self.script_graph, kind, pos); }
            }
            self.recompile_script();
            self.modified = true;
        }

        ui.separator();
        let is_spawnable = |entry: &&AssetEntry| matches!(
            entry.kind,
            AssetKind::ModelGlb | AssetKind::ModelObj | AssetKind::ModelPly
                | AssetKind::TerrainJson | AssetKind::Texture | AssetKind::AnimBvh
        );
        let spawnable_count = assets.entries.iter().filter(is_spawnable).count();
        if spawnable_count > 0 {
            if self.selected_asset_idx >= spawnable_count {
                self.selected_asset_idx = 0;
            }
            let sel_label = assets.entries.iter().filter(is_spawnable)
                .nth(self.selected_asset_idx).map(|entry| entry.rel_path.as_str()).unwrap_or("");
            egui::ComboBox::from_id_salt(if allow_vm_controls {
                "assets_folder_cb"
            } else {
                "subscript_assets_folder_cb"
            })
            .selected_text(sel_label)
            .show_ui(ui, |ui| {
                for (idx, entry) in assets.entries.iter().filter(is_spawnable).enumerate() {
                    let text = format!("[{}] {}", entry.kind.label(), entry.rel_path);
                    ui.selectable_value(&mut self.selected_asset_idx, idx, text);
                }
            });
            if ui.button("+ Asset Node").clicked() {
                let entry = assets.entries.iter().filter(is_spawnable).nth(self.selected_asset_idx)
                    .expect("selected spawnable asset index is valid");
                let offset = self.script_graph.nodes.len() as f32 * 26.0;
                let pos = [240.0 + (offset % 300.0), 80.0 + (offset % 160.0)];
                let (kind, path_pin_idx) = match entry.kind {
                    AssetKind::TerrainJson => (ScriptNodeKind::AddJsonTerrain, 1usize),
                    AssetKind::Texture => (ScriptNodeKind::SetTexture, 2usize),
                    AssetKind::AnimBvh => (ScriptNodeKind::LoadBvhAnim, 2usize),
                    AssetKind::ModelPly => (ScriptNodeKind::AddPlySplat, 1usize),
                    _ => (ScriptNodeKind::AddGlb, 1usize),
                };
                let nid = add_script_node(&mut self.script_graph, kind, pos);
                if let Some(n) = self.script_graph.node_mut(nid) {
                    if let Some(pin) = n.inputs.get_mut(path_pin_idx) {
                        pin.default_value = PinDefault::String(entry.rel_path.clone());
                    }
                }
                self.recompile_script();
                self.modified = true;
            }
        }
        if allow_rescan && ui.button("Rescan assets/").clicked() {
            rescan_clicked = true;
        }

        ui.separator();
        if allow_vm_controls {
            if self.script_running {
                if ui
                    .add(egui::Button::new("■ STOP").fill(Color32::from_rgb(150, 45, 52)))
                    .clicked()
                {
                    self.stop_requested = true;
                }
            } else if ui
                .add(egui::Button::new("▶ PLAY").fill(Color32::from_rgb(35, 125, 75)))
                .clicked()
            {
                if self.recompile_script() {
                    self.play_requested = true;
                }
            }
        }
        if ui.button("Compile").clicked() {
            self.recompile_script();
        }
        ui.label(format!(
            "Start: {} | Tick: {} | Regs: {}",
            self.compiled_script.on_start.len(),
            self.compiled_script.on_tick.len(),
            self.compiled_script.register_count
        ));
        if !self.script_status.is_empty() {
            ui.colored_label(
                if self.script_running {
                    Color32::LIGHT_GREEN
                } else {
                    Color32::GRAY
                },
                &self.script_status,
            );
        }
        rescan_clicked
    }

    fn draw_canvas_area(&mut self, ui: &mut egui::Ui, assets: Option<&AssetRegistry>) {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(18, 21, 28));

        if response.dragged_by(egui::PointerButton::Middle)
            || response.dragged_by(egui::PointerButton::Secondary)
        {
            self.pan += response.drag_delta();
        }
        if response.secondary_clicked() {
            self.pending_output_pin = None;
            if self.active_tab == GraphEditorTab::VisualScript {
                if let Some(pointer) = response.interact_pointer_pos() {
                    self.context_menu_graph_pos = Some([
                        pointer.x - rect.left() - self.pan.x,
                        pointer.y - rect.top() - self.pan.y,
                    ]);
                }
            }
        }

        // Background grid
        let step = 32.0 * self.zoom;
        let mut x = rect.left() + (self.pan.x % step);
        while x < rect.right() {
            painter.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                Stroke::new(1.0_f32, Color32::from_rgb(28, 32, 42)),
            );
            x += step;
        }
        let mut y = rect.top() + (self.pan.y % step);
        while y < rect.bottom() {
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                Stroke::new(1.0_f32, Color32::from_rgb(28, 32, 42)),
            );
            y += step;
        }

        match self.active_tab {
            GraphEditorTab::ShaderNodes => {
                let (dirty, moved) = draw_graph_nodes(
                    ui,
                    &painter,
                    rect,
                    self.pan,
                    &mut self.shader_graph,
                    &mut self.pending_output_pin,
                    &mut self.selected_node,
                    &mut self.connected_inputs_scratch,
                    assets,
                    |kind| shader_node_color(*kind),
                );
                if dirty {
                    self.recompile_shader();
                    self.modified = true;
                } else if moved {
                    self.modified = true;
                }
            }
            GraphEditorTab::VisualScript => {
                let (dirty, moved) = draw_graph_nodes(
                    ui,
                    &painter,
                    rect,
                    self.pan,
                    &mut self.script_graph,
                    &mut self.pending_output_pin,
                    &mut self.selected_node,
                    &mut self.connected_inputs_scratch,
                    assets,
                    |kind| script_node_color(*kind),
                );
                if dirty {
                    self.recompile_script();
                    self.modified = true;
                } else if moved {
                    self.modified = true;
                }
            }
        }

        if self.active_tab == GraphEditorTab::VisualScript {
            response.context_menu(|ui| {
                ui.set_min_width(260.0);
                ui.label("Add Visual Script Node");
                ui.add(
                    egui::TextEdit::singleline(&mut self.context_menu_search)
                        .hint_text("Search nodes...")
                        .desired_width(f32::INFINITY),
                );
                ui.separator();

                let query = self.context_menu_search.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for &kind in script_node_catalog() {
                        let (name, _, _) = script_node_spec(kind);
                        if !query.is_empty() && !name.to_ascii_lowercase().contains(&query) {
                            continue;
                        }
                        if ui.selectable_label(false, name).clicked() {
                            let offset = self.context_menu_graph_pos.unwrap_or([160.0, 100.0]);
                            add_script_node(&mut self.script_graph, kind, offset);
                            self.recompile_script();
                            self.modified = true;
                            self.context_menu_search.clear();
                            self.context_menu_graph_pos = None;
                            ui.close_menu();
                        }
                    }
                });
            });
        }

        let delete_selected = self.selected_node.is_some()
            && ui.input(|i| i.key_pressed(egui::Key::Delete))
            && !ui.ctx().wants_keyboard_input();
        if delete_selected {
            if let Some(id) = self.selected_node.take() {
                match self.active_tab {
                    GraphEditorTab::ShaderNodes => {
                        self.shader_graph.nodes.retain(|node| node.id != id);
                        self.shader_graph
                            .edges
                            .retain(|edge| edge.from_node != id && edge.to_node != id);
                        self.recompile_shader();
                    }
                    GraphEditorTab::VisualScript => {
                        self.script_graph.nodes.retain(|node| node.id != id);
                        self.script_graph
                            .edges
                            .retain(|edge| edge.from_node != id && edge.to_node != id);
                        self.recompile_script();
                    }
                }
                self.modified = true;
            }
        }
    }

    fn draw_script_variables_panel(&mut self, ui: &mut egui::Ui) {
        ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
        ui.heading("Variables");
        ui.label("Project-level Visual Script data");
        if ui.button("+ Add Variable").clicked() {
            let id = self.next_script_variable_id.max(1);
            self.next_script_variable_id = id.saturating_add(1);
            let base_name = format!("Variable{id}");
            let mut name = base_name.clone();
            let mut suffix = 2_u32;
            while self.script_variables.iter().any(|variable| variable.name == name) {
                name = format!("{base_name}_{suffix}");
                suffix = suffix.saturating_add(1);
            }
            self.script_variables.push(ScriptVariable::new(
                id,
                name,
                ScriptVariableType::Number,
            ));
            self.modified = true;
        }

        ui.separator();
        let variables = &mut self.script_variables;
        let drafts = &mut self.object_json_drafts;
        let mut changed = false;
        let mut remove_id = None;
        let mut propagate_variables = Vec::new();
        egui::ScrollArea::vertical()
            .id_salt("visual_script_variables_panel")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if variables.is_empty() {
                    ui.weak("No variables yet. Add one to define shared script data.");
                }
                for variable in variables.iter_mut() {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(
                                egui::TextEdit::singleline(&mut variable.name)
                                    .desired_width(ui.available_width().min(78.0))
                                    .hint_text("Variable name"),
                            ).changed() {
                                changed = true;
                            }
                            let type_label = match variable.ty {
                                ScriptVariableType::Number => "Number",
                                ScriptVariableType::Boolean => "Boolean",
                                ScriptVariableType::String => "String",
                                ScriptVariableType::Object => "Object",
                            };
                            egui::ComboBox::from_id_salt(("script_variable_type", variable.id))
                                .selected_text(type_label)
                                .width(ui.available_width().min(68.0))
                                .show_ui(ui, |ui| {
                                    for (ty, label) in [
                                        (ScriptVariableType::Number, "Number"),
                                        (ScriptVariableType::Boolean, "Boolean"),
                                        (ScriptVariableType::String, "String"),
                                        (ScriptVariableType::Object, "Object"),
                                    ] {
                                        if ui.selectable_value(&mut variable.ty, ty, label).changed() {
                                            variable.normalize_default();
                                            drafts.remove(&variable.id);
                                            changed = true;
                                        }
                                    }
                                });
                            if ui.small_button("Propagate").on_hover_text("Add Get and Set nodes to the main graph").clicked() {
                                propagate_variables.push(variable.clone());
                            }
                            if ui.small_button("×").on_hover_text("Remove variable").clicked() {
                                remove_id = Some(variable.id);
                            }
                        });

                        match &mut variable.default_value {
                            ScriptValue::Number(value) => {
                                ui.horizontal(|ui| {
                                    ui.label("Default");
                                    if ui.add(egui::DragValue::new(value).speed(0.1).max_decimals(3)).changed() {
                                        changed = true;
                                    }
                                });
                            }
                            ScriptValue::Boolean(value) => {
                                if ui.checkbox(value, "Default value").changed() {
                                    changed = true;
                                }
                            }
                            ScriptValue::String(value) => {
                                ui.label("Default");
                                if ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width().min(210.0))).changed() {
                                    changed = true;
                                }
                            }
                            ScriptValue::Object(value) => {
                                ui.label("Default JSON object");
                                let draft = drafts.entry(variable.id).or_insert_with(|| {
                                    serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into())
                                });
                                let response = ui.add(
                                    egui::TextEdit::multiline(draft)
                                        .desired_width(ui.available_width().min(218.0))
                                        .desired_rows(4)
                                        .font(egui::TextStyle::Monospace),
                                );
                                if response.changed() {
                                    match serde_json::from_str::<std::collections::BTreeMap<String, ScriptValue>>(draft) {
                                        Ok(parsed) => {
                                            *value = parsed;
                                            changed = true;
                                        }
                                        Err(_) => {}
                                    }
                                }
                                if serde_json::from_str::<std::collections::BTreeMap<String, ScriptValue>>(draft).is_err() {
                                    ui.colored_label(Color32::LIGHT_RED, "Invalid JSON object");
                                } else {
                                    ui.weak("Nested objects, arrays and null are supported.");
                                }
                            }
                            ScriptValue::Null => {
                                ui.horizontal(|ui| {
                                    ui.label("Default");
                                    ui.weak("null");
                                });
                            }
                            ScriptValue::Array(values) => {
                                ui.horizontal(|ui| {
                                    ui.label("Default array");
                                    ui.weak(format!("{} item(s)", values.len()));
                                });
                            }
                        }
                    });
                    ui.add_space(3.0);
                }
            });

        if let Some(id) = remove_id {
            self.script_variables.retain(|variable| variable.id != id);
            self.object_json_drafts.remove(&id);
            self.script_graph.nodes.retain(|node| !matches!(node.kind, ScriptNodeKind::GetVariable(variable_id) | ScriptNodeKind::SetVariable(variable_id) if variable_id == id));
            let node_ids: std::collections::HashSet<_> = self.script_graph.nodes.iter().map(|node| node.id).collect();
            self.script_graph.edges.retain(|edge| node_ids.contains(&edge.from_node) && node_ids.contains(&edge.to_node));
            changed = true;
        }
        for variable in propagate_variables {
            let offset = self.script_graph.nodes.len() as f32 * 22.0;
            add_script_variable_nodes(
                &mut self.script_graph,
                &variable,
                [220.0 + (offset % 320.0), 90.0 + (offset % 180.0)],
            );
            changed = true;
        }
        if changed {
            self.recompile_script();
            self.modified = true;
        }
    }

    pub fn draw_visual_script(&mut self, ui: &mut egui::Ui, assets: &AssetRegistry) {
        self.active_tab = GraphEditorTab::VisualScript;
        ui.horizontal_wrapped(|ui| {
            self.draw_visual_script_toolbar(ui, assets, false, false);
            if self.pending_output_pin.is_some() {
                ui.colored_label(
                    Color32::from_rgb(255, 220, 90),
                    "Click an Input socket to connect (Right-Click to cancel)",
                );
            }
        });
        self.draw_canvas_area(ui, Some(assets));
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, assets: &mut AssetRegistry) {
        self.draw_with_material_context(ui, assets, None, &[]);
    }

    /// Main editor shader canvas. Material choices are derived from the currently
    /// selected hierarchy entity and are intentionally not used by sub-editors.
    pub fn draw_with_material_context(
        &mut self,
        ui: &mut egui::Ui,
        assets: &mut AssetRegistry,
        selected_object: Option<&str>,
        material_choices: &[(String, String)],
    ) {
        let context_entity = selected_object.map(str::to_owned);
        if self.material_context_entity != context_entity {
            self.material_context_entity = context_entity;
            self.material_graph_auto_follow_paused = false;
        }

        if !self.material_graph_auto_follow_paused && self.active_tab == GraphEditorTab::ShaderNodes {
            let active_is_available = self.editing_material_asset.as_ref()
                .map(|active| material_choices.iter().any(|(_, path)| path == active))
                .unwrap_or(false);
            if !active_is_available {
                if let Some((_, path)) = material_choices.first() {
                    self.pending_material_graph_switch = Some(path.clone());
                    self.pending_close_material_graph = false;
                } else if self.editing_material_asset.is_some() {
                    self.pending_close_material_graph = true;
                    self.pending_material_graph_switch = None;
                }
            }
        }

        let mut rescan_assets = false;
        ui.horizontal_wrapped(|ui| {
            if self.active_tab == GraphEditorTab::ShaderNodes {
                ui.label(format!(
                    "Selected Object: {}",
                    selected_object.unwrap_or("None")
                ));
                if !material_choices.is_empty() {
                    let selected_label = self.editing_material_asset.as_ref()
                        .and_then(|active| material_choices.iter()
                            .find(|(_, path)| path == active)
                            .map(|(label, _)| label.as_str()))
                        .unwrap_or("Choose mesh material...");
                    egui::ComboBox::from_id_salt("selected_object_material_graph")
                        .selected_text(selected_label)
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            for (label, path) in material_choices {
                                if ui.selectable_label(
                                    self.editing_material_asset.as_deref() == Some(path.as_str()),
                                    label,
                                ).clicked() {
                                    self.pending_material_graph_switch = Some(path.clone());
                                    self.pending_close_material_graph = false;
                                    self.material_graph_auto_follow_paused = false;
                                }
                            }
                        });
                } else if selected_object.is_some() {
                    ui.weak("No material assets on this object yet.");
                }
                if self.editing_material_asset.is_some()
                    && ui.button("Project Shader Lab").clicked()
                {
                    self.pending_close_material_graph = true;
                    self.pending_material_graph_switch = None;
                    self.material_graph_auto_follow_paused = true;
                }
                ui.separator();
            }
            if let Some(path) = self.editing_material_asset.clone() {
                ui.label(format!("Material Asset: {path}"));
                ui.separator();
            }
            if ui
                .selectable_value(
                    &mut self.active_tab,
                    GraphEditorTab::ShaderNodes,
                    "Shader Node Graph (WGSL)",
                )
                .clicked()
            {
                self.pending_output_pin = None;
            }
            if ui
                .selectable_value(
                    &mut self.active_tab,
                    GraphEditorTab::VisualScript,
                    "Visual Script VM",
                )
                .clicked()
            {
                self.pending_output_pin = None;
            }
            ui.separator();

            match self.active_tab {
                GraphEditorTab::ShaderNodes => {
                    let catalog = shader_node_catalog();
                    self.add_shader_idx = self.add_shader_idx.min(catalog.len().saturating_sub(1));
                    let cur_name = shader_node_spec(catalog[self.add_shader_idx]).0;
                    egui::ComboBox::from_id_salt("add_shader_node_cb")
                        .selected_text(cur_name)
                        .show_ui(ui, |ui| {
                            for (idx, &kind) in catalog.iter().enumerate() {
                                let (name, _, _) = shader_node_spec(kind);
                                ui.selectable_value(&mut self.add_shader_idx, idx, name);
                            }
                        });
                    if ui.button("+ Add Shader Node").clicked() {
                        let offset = self.shader_graph.nodes.len() as f32 * 24.0;
                        add_shader_node(
                            &mut self.shader_graph,
                            catalog[self.add_shader_idx],
                            [180.0 + (offset % 240.0), 80.0 + (offset % 140.0)],
                        );
                        self.recompile_shader();
                        self.modified = true;
                    }
                    ui.separator();
                    if ui.button("Compile & Validate").clicked() {
                        self.recompile_shader();
                    }
                    ui.checkbox(&mut self.show_wgsl_source, "Show WGSL");
                    if self.validation.valid {
                        ui.colored_label(Color32::from_rgb(90, 220, 140), "WGSL Valid (naga)");
                    } else {
                        ui.colored_label(Color32::from_rgb(240, 90, 90), "WGSL Error");
                    }
                }
                GraphEditorTab::VisualScript => {
                    rescan_assets = self.draw_visual_script_toolbar(ui, assets, true, true);
                }
            }
            if self.pending_output_pin.is_some() {
                ui.colored_label(
                    Color32::from_rgb(255, 220, 90),
                    "Click an Input socket to connect (Right-Click to cancel)",
                );
            }
        });

        if rescan_assets {
            assets.rescan();
        }

        if self.active_tab == GraphEditorTab::ShaderNodes && !self.validation.valid {
            if let Some(err) = &self.validation.error {
                ui.colored_label(Color32::from_rgb(255, 110, 110), err);
            }
        }

        if self.active_tab == GraphEditorTab::ShaderNodes && self.show_wgsl_source {
            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                ui.code(&self.validation.wgsl_source);
            });
        }

        if self.active_tab == GraphEditorTab::VisualScript {
            // `horizontal` only starts with a single-line height. Give this
            // row the full remaining panel size so the graph canvas has room
            // below the toolbar instead of being clipped to its first row.
            let content_size = ui.available_size();
            ui.allocate_ui_with_layout(
                content_size,
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    let panel_height = ui.available_height();
                    let variables_width = (ui.available_width() * 0.32).min(246.0).max(0.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(variables_width, panel_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.draw_script_variables_panel(ui),
                    );
                    ui.separator();
                    let canvas_size = ui.available_size().max(Vec2::ZERO);
                    ui.allocate_ui_with_layout(
                        canvas_size,
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.draw_canvas_area(ui, Some(assets)),
                    );
                },
            );
        } else {
            self.draw_canvas_area(ui, Some(assets));
        }
    }
}


#[cfg(test)]
mod material_graph_edit_tests {
    use super::*;


    #[test]
    fn texture_sample_asset_pin_lists_only_texture_assets() {
        let filter = asset_filter_for_pin("Texture Sample", "texture")
            .expect("Texture Sample texture input should expose the asset picker");
        let texture = AssetEntry {
            rel_path: "textures/albedo.png".into(),
            kind: AssetKind::Texture,
            byte_len: 128,
        };
        let material = AssetEntry {
            rel_path: "materials/stone.material".into(),
            kind: AssetKind::Material,
            byte_len: 256,
        };
        assert!(filter(&texture));
        assert!(!filter(&material));
    }

    #[test]
    fn material_graph_edit_preserves_project_shader_graph() {
        let mut state = NodeCanvasState::default();
        let project_node_count = state.shader_graph.nodes.len();
        let mut material_graph = demo_shader_graph();
        add_shader_node(
            &mut material_graph,
            ShaderNodeKind::ConstFloat,
            [420.0, 180.0],
        );
        let material_node_count = material_graph.nodes.len();

        state.begin_material_graph_edit(
            "materials/Test.material".into(),
            Some(material_graph),
        );
        assert_eq!(state.shader_graph.nodes.len(), material_node_count);
        assert_eq!(state.project_shader_graph().nodes.len(), project_node_count);
        assert_eq!(
            state.editing_material_asset.as_deref(),
            Some("materials/Test.material")
        );

        state.end_material_graph_edit();
        assert_eq!(state.shader_graph.nodes.len(), project_node_count);
        assert!(state.editing_material_asset.is_none());
    }
}


fn is_asset_path_pin(pin_name: &str) -> bool {
    let pin = pin_name.to_ascii_lowercase();
    pin.contains("path")
        || pin.contains("texture")
        || pin.contains("image")
        || pin.contains("bvh")
        || pin.contains("anim")
        || pin.contains("asset")
        || pin.contains("glb")
        || pin == "tex"
}

fn asset_filter_for_pin(
    node_title: &str,
    pin_name: &str,
) -> Option<fn(&AssetEntry) -> bool> {
    let pin = pin_name.to_ascii_lowercase();
    let title = node_title.to_ascii_lowercase();

    // Non-asset free-form text pins never show an asset dropdown
    if matches!(
        pin.as_str(),
        "name" | "element_name" | "url" | "room" | "label" | "controller" | "target_shape"
    ) {
        return None;
    }

    if pin.contains("texture") || pin.contains("image") || pin == "tex" {
        Some(|e| e.kind == AssetKind::Texture)
    } else if pin.contains("bvh") || pin.contains("anim") {
        Some(|e| e.kind == AssetKind::AnimBvh)
    } else if pin.contains("ply") || pin.contains("splat") || (title.contains("ply") && pin.contains("path")) {
        Some(|e| e.kind == AssetKind::ModelPly)
    } else if title.contains("terrain") && pin.contains("path") {
        Some(|e| e.kind == AssetKind::TerrainJson)
    } else if pin.contains("glb") || (title.contains("glb") && (pin.contains("path") || pin == "source")) {
        Some(|e| e.kind == AssetKind::ModelGlb)
    } else if pin == "source" && title.contains("mesh") {
        Some(|e| {
            matches!(
                e.kind,
                AssetKind::ModelGlb
                    | AssetKind::ModelObj
                    | AssetKind::ModelPly
                    | AssetKind::TerrainJson
            )
        })
    } else if pin.contains("asset") || pin.contains("path") || (title.contains("asset") && pin == "text") {
        Some(|e| e.kind != AssetKind::Other)
    } else {
        None
    }
}

fn pin_color(ty: PinType) -> Color32 {
    match ty {
        PinType::Exec => Color32::from_rgb(245, 245, 250),
        PinType::Float => Color32::from_rgb(100, 210, 170),
        PinType::Vec2 => Color32::from_rgb(110, 180, 245),
        PinType::Vec3 => Color32::from_rgb(245, 195, 85),
        PinType::Vec4 => Color32::from_rgb(220, 120, 240),
        PinType::Bool => Color32::from_rgb(240, 95, 95),
        PinType::String => Color32::from_rgb(235, 130, 195),
    }
}

#[inline]
fn pin_y(top_y: f32, pin_idx: usize) -> f32 {
    top_y + HEADER_H + 14.0 + pin_idx as f32 * ROW_H
}

fn script_node_color(kind: ScriptNodeKind) -> Color32 {
    match script_node_category(kind) {
        ScriptNodeCategory::Events => Color32::from_rgb(255, 82, 92),
        ScriptNodeCategory::SceneAndAssets => Color32::from_rgb(75, 160, 255),
        ScriptNodeCategory::Transform => Color32::from_rgb(255, 165, 72),
        ScriptNodeCategory::MathAndVector => Color32::from_rgb(210, 90, 255),
        ScriptNodeCategory::Conversions => Color32::from_rgb(70, 205, 235),
        ScriptNodeCategory::Flow => Color32::from_rgb(255, 210, 70),
        ScriptNodeCategory::VertexAnimAndPhysics => Color32::from_rgb(70, 225, 125),
        ScriptNodeCategory::RenderAndNet => Color32::from_rgb(65, 210, 220),
        ScriptNodeCategory::Controllers => Color32::from_rgb(100, 190, 255),
        ScriptNodeCategory::GameUI => Color32::from_rgb(255, 110, 150),
        ScriptNodeCategory::Comments => Color32::from_rgb(135, 145, 160),
        ScriptNodeCategory::All => Color32::from_rgb(150, 160, 180),
        ScriptNodeCategory::Variables => Color32::from_rgb(190, 150, 255),
    }
}

fn shader_node_color(kind: ShaderNodeKind) -> Color32 {
    match kind {
        ShaderNodeKind::ConstFloat | ShaderNodeKind::ConstVec3 | ShaderNodeKind::Time => {
            Color32::from_rgb(255, 82, 92)
        }
        ShaderNodeKind::Add | ShaderNodeKind::Sub | ShaderNodeKind::Mul
        | ShaderNodeKind::Sin | ShaderNodeKind::Cos | ShaderNodeKind::Mix
        | ShaderNodeKind::Clamp | ShaderNodeKind::Smoothstep => Color32::from_rgb(210, 90, 255),
        ShaderNodeKind::PbrOutput => Color32::from_rgb(70, 225, 125),
        _ => Color32::from_rgb(65, 190, 220),
    }
}

fn draw_graph_nodes<K>(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    canvas_rect: Rect,
    pan: Vec2,
    graph: &mut NodeGraph<K>,
    pending_output_pin: &mut Option<(NodeId, usize)>,
    selected_node: &mut Option<NodeId>,
    connected_inputs_scratch: &mut Vec<bool>,
    assets: Option<&AssetRegistry>,
    node_color: impl Fn(&K) -> Color32,
) -> (bool, bool) {
    // Enforce the graph viewport as a hard boundary for both painting and
    // interaction. Nodes and wires may extend beyond it in graph space, but
    // must never spill into adjacent editor panels.
    let clip_rect = canvas_rect.intersect(ui.clip_rect());
    ui.set_clip_rect(clip_rect);
    let painter = painter.with_clip_rect(clip_rect);

    let origin = canvas_rect.left_top().to_vec2() + pan;
    let mut graph_dirty = false;
    let mut node_moved = false;

    // 1. Draw existing Bezier wires
    for edge in &graph.edges {
        let Some(src) = graph.node(edge.from_node) else {
            continue;
        };
        let Some(dst) = graph.node(edge.to_node) else {
            continue;
        };
        let p0 = Pos2::new(
            origin.x + src.pos[0] + node_width(&src.title, &src.inputs, &src.outputs) - 8.0,
            pin_y(origin.y + src.pos[1], edge.from_pin),
        );
        let p3 = Pos2::new(
            origin.x + dst.pos[0] + 8.0,
            pin_y(origin.y + dst.pos[1], edge.to_pin),
        );
        let dx = ((p3.x - p0.x).abs() * 0.5).max(40.0);
        let p1 = Pos2::new(p0.x + dx, p0.y);
        let p2 = Pos2::new(p3.x - dx, p3.y);
        let color = src
            .outputs
            .get(edge.from_pin)
            .map(|p| pin_color(p.ty))
            .unwrap_or(Color32::WHITE);
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            [p0, p1, p2, p3],
            false,
            Color32::TRANSPARENT,
            Stroke::new(2.2_f32, color),
        ));
    }

    // Snapshot connected input status before mutable iteration
    connected_inputs_scratch.clear();
    for node in &graph.nodes {
        for i in 0..node.inputs.len() {
            connected_inputs_scratch.push(graph.input_source(node.id, i).is_some());
        }
    }

    let mut connect_request: Option<(NodeId, usize, NodeId, usize)> = None;
    let mut disconnect_request: Option<(NodeId, usize)> = None;

    // 2. Draw draggable nodes + pin sockets + inline default-value editors
    let mut connected_offset = 0;
    for node in graph.nodes.iter_mut() {
        let connected_start = connected_offset;
        connected_offset += node.inputs.len();
        let pin_rows = node.inputs.len().max(node.outputs.len()).max(1);
        let node_h = HEADER_H + 8.0 + pin_rows as f32 * ROW_H + 6.0;
        let top_left = Pos2::new(origin.x + node.pos[0], origin.y + node.pos[1]);
        let node_w = node_width(&node.title, &node.inputs, &node.outputs);
        let node_rect = Rect::from_min_size(top_left, Vec2::new(node_w, node_h));
        let header_rect = Rect::from_min_size(top_left, Vec2::new(node_w, HEADER_H));

        // Drag node via its header so inline default widgets don't fight dragging
        let drag_resp = ui.interact(
            header_rect,
            ui.id().with(("node_hdr", node.id)),
            egui::Sense::click_and_drag(),
        );
        if drag_resp.clicked() {
            *selected_node = Some(node.id);
        }
        if drag_resp.dragged() {
            let delta = drag_resp.drag_delta();
            if delta.length_sq() > 0.0 {
                node.pos[0] += delta.x;
                node.pos[1] += delta.y;
                node_moved = true;
            }
        }

        let category_color = node_color(&node.kind);
        let header_color = Color32::from_rgb(
            (category_color.r() as f32 * 0.34 + 24.0) as u8,
            (category_color.g() as f32 * 0.34 + 28.0) as u8,
            (category_color.b() as f32 * 0.34 + 38.0) as u8,
        );
        let border_color = Color32::from_rgb(
            (category_color.r() as f32 * 0.58) as u8,
            (category_color.g() as f32 * 0.58) as u8,
            (category_color.b() as f32 * 0.58) as u8,
        );
        // Keep the node body clearly separated from the canvas background.
        painter.rect_filled(node_rect, 0.0, Color32::from_rgb(31, 36, 48));
        let is_selected = *selected_node == Some(node.id);
        painter.rect_stroke(
            node_rect,
            0.0,
            Stroke::new(
                if is_selected { 2.2_f32 } else { 1.2_f32 },
                if is_selected { Color32::from_rgb(80, 220, 160) } else { border_color },
            ),
        );
        painter.rect_filled(header_rect, 0.0, header_color);
        painter.rect_filled(
            Rect::from_min_size(top_left, Vec2::new(4.0, HEADER_H)),
            0.0,
            category_color,
        );
        painter.circle_filled(
            Pos2::new(top_left.x + 11.0, top_left.y + HEADER_H * 0.5),
            4.0,
            if is_selected { Color32::from_rgb(80, 220, 160) } else { Color32::from_rgb(105, 118, 140) },
        );
        painter.text(
            Pos2::new(top_left.x + node_w * 0.5, top_left.y + HEADER_H * 0.5),
            egui::Align2::CENTER_CENTER,
            &node.title,
            egui::FontId::proportional(12.0),
            Color32::from_rgb(235, 240, 250),
        );

        let conn_flags = &connected_inputs_scratch[connected_start..connected_offset];

        for (i, pin) in node.inputs.iter_mut().enumerate() {
            let py = pin_y(top_left.y, i);
            let socket_center = Pos2::new(top_left.x + 8.0, py);
            let socket_rect = Rect::from_center_size(socket_center, Vec2::splat(13.0));
            let s_resp = ui.interact(
                socket_rect,
                ui.id().with(("in_pin", node.id, i)),
                egui::Sense::click(),
            );
            if s_resp.clicked() {
                if let Some((src_node, src_pin)) = *pending_output_pin {
                    connect_request = Some((src_node, src_pin, node.id, i));
                    *pending_output_pin = None;
                }
            }
            if s_resp.secondary_clicked() {
                disconnect_request = Some((node.id, i));
            }

            painter.circle_filled(socket_center, 4.8, pin_color(pin.ty));
            painter.text(
                Pos2::new(top_left.x + 18.0, py),
                egui::Align2::LEFT_CENTER,
                &pin.name,
                egui::FontId::proportional(10.5),
                Color32::from_rgb(195, 205, 220),
            );

            // Render inline editable default value whenever no incoming wire is attached
            if !conn_flags[i] && pin.default_value != PinDefault::None {
                let edit_rect = Rect::from_min_size(
                    Pos2::new(top_left.x + 76.0, py - 9.0),
                    Vec2::new((node_w - 86.0).max(48.0), 18.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(edit_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                child.set_clip_rect(clip_rect);
                child.spacing_mut().item_spacing.x = 2.0;
                match &mut pin.default_value {
                    PinDefault::Float(v) => {
                        if child
                            .add(egui::DragValue::new(v).speed(0.05).max_decimals(2))
                            .changed()
                        {
                            graph_dirty = true;
                        }
                    }
                    PinDefault::Vec2(v) => {
                        for c in v.iter_mut() {
                            if child
                                .add(egui::DragValue::new(c).speed(0.05).max_decimals(2))
                                .changed()
                            {
                                graph_dirty = true;
                            }
                        }
                    }
                    PinDefault::Vec3(v) => {
                        for c in v.iter_mut() {
                            if child
                                .add(egui::DragValue::new(c).speed(0.05).max_decimals(1))
                                .changed()
                            {
                                graph_dirty = true;
                            }
                        }
                    }
                    PinDefault::Vec4(v) => {
                        for c in v.iter_mut() {
                            if child
                                .add(egui::DragValue::new(c).speed(0.05).max_decimals(1))
                                .changed()
                            {
                                graph_dirty = true;
                            }
                        }
                    }
                    PinDefault::Bool(b) => {
                        if child.checkbox(b, "").changed() {
                            graph_dirty = true;
                        }
                    }
                    PinDefault::String(s) => {
                        let asset_filter = asset_filter_for_pin(&node.title, &pin.name);
                        let is_asset_path = is_asset_path_pin(&pin.name);
                        if let Some(filter) = asset_filter {
                            if let Some(registry) = assets {
                                child.horizontal(|ui| {
                                    if !is_asset_path {
                                        let text_width = (node_w - 118.0).clamp(48.0, 132.0);
                                        if ui
                                            .add(egui::TextEdit::singleline(s).desired_width(text_width))
                                            .on_hover_text("Use the dropdown to select an asset")
                                            .changed()
                                        {
                                            graph_dirty = true;
                                        }
                                    }
                                    let combo_width = if is_asset_path {
                                        (node_w - 86.0).clamp(48.0, 160.0)
                                    } else {
                                        28.0
                                    };
                                    egui::ComboBox::from_id_salt(("asset_path", node.id, i))
                                        .width(combo_width)
                                        .selected_text(if is_asset_path {
                                            if s.is_empty() { "Select asset…".to_owned() } else { compact_asset_label(s) }
                                        } else {
                                            "▾".to_owned()
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.set_width(230.0);
                                            ui.set_max_width(230.0);
                                            let matching: Vec<&AssetEntry> = registry
                                                .entries
                                                .iter()
                                                .filter(|entry| filter(entry))
                                                .collect();
                                            if matching.is_empty() {
                                                ui.weak("No matching assets in assets/");
                                            } else {
                                                let mut last_folder: Option<&str> = None;
                                                for entry in matching {
                                                    let folder = entry.folder();
                                                    if last_folder != Some(folder) {
                                                        if last_folder.is_some() {
                                                            ui.separator();
                                                        }
                                                        let folder_label = if folder.is_empty() {
                                                            "📁 assets/".to_string()
                                                        } else {
                                                            format!("📁 assets/{folder}/")
                                                        };
                                                        ui.small(
                                                            egui::RichText::new(folder_label)
                                                                .color(Color32::from_rgb(135, 165, 210)),
                                                        );
                                                        last_folder = Some(folder);
                                                    }
                                                    let label = format!(
                                                        "[{}] {}",
                                                        entry.kind.label(),
                                                        compact_asset_label(&entry.rel_path)
                                                    );
                                                    if ui
                                                        .add_sized([218.0, 22.0], egui::SelectableLabel::new(s.as_str() == entry.rel_path.as_str(), label))
                                                        .on_hover_text(&entry.rel_path)
                                                        .clicked()
                                                    {
                                                        graph_dirty = true;
                                                    }
                                                }
                                            }
                                        });
                                });
                            } else if is_asset_path {
                                child.weak("Asset list unavailable");
                            } else if child
                                .add(egui::TextEdit::singleline(s).desired_width((node_w - 86.0).clamp(48.0, 132.0)))
                                .changed()
                            {
                                graph_dirty = true;
                            }
                        } else if child
                            .add(egui::TextEdit::singleline(s).desired_width((node_w - 86.0).clamp(48.0, 132.0)))
                            .changed()
                        {
                            graph_dirty = true;
                        }
                    }
                    PinDefault::None => {}
                }
            }
        }

        for (i, pin) in node.outputs.iter().enumerate() {
            let py = pin_y(top_left.y, i);
            let socket_center = Pos2::new(top_left.x + node_w - 8.0, py);
            let socket_rect = Rect::from_center_size(socket_center, Vec2::splat(13.0));
            let s_resp = ui.interact(
                socket_rect,
                ui.id().with(("out_pin", node.id, i)),
                egui::Sense::click(),
            );
            if s_resp.clicked() {
                *pending_output_pin = Some((node.id, i));
            }
            let is_pending = *pending_output_pin == Some((node.id, i));
            painter.circle_filled(
                socket_center,
                if is_pending { 6.2 } else { 4.8 },
                pin_color(pin.ty),
            );
            painter.text(
                Pos2::new(top_left.x + node_w - 18.0, py),
                egui::Align2::RIGHT_CENTER,
                &pin.name,
                egui::FontId::proportional(10.5),
                Color32::from_rgb(195, 205, 220),
            );
        }
    }

    if let Some((fn_id, fp, tn_id, tp)) = connect_request {
        if graph.connect(fn_id, fp, tn_id, tp).is_ok() {
            graph_dirty = true;
        }
    }
    if let Some((tn_id, tp)) = disconnect_request {
        graph.disconnect_input(tn_id, tp);
        graph_dirty = true;
    }

    (graph_dirty, node_moved)
}
