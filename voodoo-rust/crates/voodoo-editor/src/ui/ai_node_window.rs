//! Full-screen editor workspace for the Voodoo AI Node workflow.
//!
//! Provider transport and graph generation are intentionally not faked here.
//! This window owns transient connection settings, the task prompt, and an
//! editable Visual Script VM canvas used to inspect the graph workflow.
//! API keys remain in memory and are never written to project JSON.

use crate::assets::AssetRegistry;
use crate::ui::node_canvas::NodeCanvasState;
use egui::{Color32, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AiProvider {
    Ollama,
    OpenAiCompatible,
}

impl AiProvider {
    fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama (local / cloud)",
            Self::OpenAiCompatible => "OpenAI-compatible API",
        }
    }

    fn default_endpoint(self) -> &'static str {
        match self {
            Self::Ollama => "http://localhost:11434/v1",
            Self::OpenAiCompatible => "https://api.openai.com/v1",
        }
    }

    fn default_model(self) -> &'static str {
        match self {
            Self::Ollama => "qwen2.5-coder:latest",
            Self::OpenAiCompatible => "gpt-4.1",
        }
    }
}

/// Transient UI state for the AI Node workspace.
/// The secret is deliberately not persisted to project or workspace JSON.
pub struct AiNodeWindowState {
    pub open: bool,
    provider: AiProvider,
    endpoint: String,
    model: String,
    api_key: String,
    prompt: String,
    node_canvas: NodeCanvasState,
}

impl Default for AiNodeWindowState {
    fn default() -> Self {
        let provider = AiProvider::Ollama;
        let mut node_canvas = NodeCanvasState::default();
        node_canvas.active_tab = crate::ui::node_canvas::GraphEditorTab::VisualScript;
        Self {
            open: false,
            provider,
            endpoint: provider.default_endpoint().into(),
            model: provider.default_model().into(),
            api_key: String::new(),
            prompt: "Create a cube and push it to the right.".into(),
            node_canvas,
        }
    }
}

impl AiNodeWindowState {
    pub fn show(&mut self, ctx: &egui::Context, assets: &AssetRegistry) {
        if !self.open {
            return;
        }

        let screen = ctx.screen_rect();
        let mut open = self.open;
        egui::Window::new("Voodoo AI Node Workspace")
            .id(egui::Id::new("voodoo_ai_node_fullscreen_workspace"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .fixed_size(screen.size())
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(Color32::from_rgb(13, 17, 25))
                    .stroke(Stroke::new(1.5_f32, Color32::from_rgb(62, 86, 120)))
                    .inner_margin(10.0),
            )
            .show(ctx, |ui| {
                ui.set_min_size(screen.size() - Vec2::splat(22.0));

                ui.horizontal(|ui| {
                    ui.heading("✦ VOODOO AI NODE");
                    ui.label(
                        egui::RichText::new("VISUAL SCRIPT WORKSPACE")
                            .small()
                            .color(Color32::from_rgb(130, 180, 235)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close  ×").clicked() {
                            open = false;
                        }
                        ui.label(egui::RichText::new("FULLSCREEN").small().weak());
                    });
                });
                ui.separator();

                let workspace = ui.available_size_before_wrap().max(Vec2::ZERO);
                ui.allocate_ui_with_layout(
                    workspace,
                    egui::Layout::left_to_right(egui::Align::Min),
                    |workspace_ui| {
                        workspace_ui.set_min_size(workspace);
                        let available_width = workspace_ui.available_width().max(0.0);
                        let panel_width = (available_width * 0.38).min(350.0);
                        workspace_ui.allocate_ui_with_layout(
                            Vec2::new(panel_width, workspace_ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |panel| {
                                egui::ScrollArea::vertical()
                                    .id_salt("voodoo_ai_workspace_settings_scroll")
                                    .auto_shrink([false, false])
                                    .show(panel, |panel| {
                                        panel.heading("AI Agent");
                                        panel.label("Describe the VM behavior you want to build.");
                                        panel.add_space(8.0);

                                        let previous_provider = self.provider;
                                        egui::ComboBox::from_id_salt("voodoo_ai_provider")
                                            .width(panel.available_width())
                                            .selected_text(self.provider.label())
                                            .show_ui(panel, |ui| {
                                                ui.selectable_value(
                                                    &mut self.provider,
                                                    AiProvider::Ollama,
                                                    AiProvider::Ollama.label(),
                                                );
                                                ui.selectable_value(
                                                    &mut self.provider,
                                                    AiProvider::OpenAiCompatible,
                                                    AiProvider::OpenAiCompatible.label(),
                                                );
                                            });
                                        if self.provider != previous_provider {
                                            self.endpoint = self.provider.default_endpoint().into();
                                            self.model = self.provider.default_model().into();
                                        }

                                        panel.add_space(6.0);
                                        panel.label("Endpoint");
                                        panel.add(
                                            egui::TextEdit::singleline(&mut self.endpoint)
                                                .desired_width(f32::INFINITY),
                                        );
                                        panel.label("Model");
                                        panel.add(
                                            egui::TextEdit::singleline(&mut self.model)
                                                .desired_width(f32::INFINITY),
                                        );
                                        panel.label("API key");
                                        panel.add(
                                            egui::TextEdit::singleline(&mut self.api_key)
                                                .password(true)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("Optional for local Ollama"),
                                        );

                                        panel.separator();
                                        panel.heading("Agent Task");
                                        panel.add_sized(
                                            [panel.available_width(), 190.0],
                                            egui::TextEdit::multiline(&mut self.prompt)
                                                .hint_text("Example: create a cube, add a physics body, and apply an impulse…"),
                                        );
                                        panel.horizontal_wrapped(|ui| {
                                            if ui.button("Copy prompt").clicked() {
                                                ui.ctx().copy_text(self.prompt.clone());
                                            }
                                            if ui.button("Reset example").clicked() {
                                                self.prompt = "Create a cube and push it to the right.".into();
                                            }
                                        });

                                        panel.separator();
                                        panel.heading("Generation");
                                        panel.add_enabled(
                                            false,
                                            egui::Button::new(
                                                egui::RichText::new("✦ Generate VM Graph").strong(),
                                            ),
                                        )
                                        .on_disabled_hover_text(
                                            "Provider transport and graph-apply integration are not connected yet.",
                                        );
                                        panel.label(
                                            egui::RichText::new(
                                                "The graph catalog, operation lowering, validation, and VM materializer are implemented. AI provider requests and Apply to VM remain the next integration step.",
                                            )
                                            .weak()
                                            .small(),
                                        );
                                        panel.separator();
                                        panel.small("API keys are kept only in this window's memory and are not saved to project files.");
                                    });
                            },
                        );

                        workspace_ui.separator();
                        workspace_ui.vertical(|canvas_ui| {
                            canvas_ui.heading("VM Graph Simulator");
                            canvas_ui.label(
                                egui::RichText::new(
                                    "Live Visual Script node canvas · inspect and edit the example graph",
                                )
                                .small()
                                .weak(),
                            );
                            canvas_ui.separator();
                            let canvas_size = canvas_ui.available_size_before_wrap().max(Vec2::ZERO);
                            canvas_ui.allocate_ui_with_layout(
                                canvas_size,
                                egui::Layout::top_down(egui::Align::Min),
                                |canvas| {
                                    canvas.set_min_size(canvas_size);
                                    self.node_canvas.draw_visual_script(canvas, assets);
                                },
                            );
                        });
                    },
                );
            });
        self.open = open;
    }
}
