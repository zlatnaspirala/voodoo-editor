//! Editor window for the Voodoo AI Node workflow.
//!
//! Provider transport and graph generation are intentionally not faked here:
//! this window currently owns only editor-side configuration and prompt entry.
//! API keys remain in memory and are never written to project JSON.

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

/// Transient UI state for the AI Node editor window.
/// The secret is deliberately not persisted to project or workspace JSON.
pub struct AiNodeWindowState {
    pub open: bool,
    provider: AiProvider,
    endpoint: String,
    model: String,
    api_key: String,
    prompt: String,
}

impl Default for AiNodeWindowState {
    fn default() -> Self {
        let provider = AiProvider::Ollama;
        Self {
            open: false,
            provider,
            endpoint: provider.default_endpoint().into(),
            model: provider.default_model().into(),
            api_key: String::new(),
            prompt: "Create a cube and push it to the right.".into(),
        }
    }
}

impl AiNodeWindowState {
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }

        let mut open = self.open;
        egui::Window::new("Voodoo AI Node")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([570.0, 520.0])
            .min_width(420.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Visual Script Assistant");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("EDITOR").small().weak());
                    });
                });
                ui.label("Describe the VM behavior you want to create.");
                ui.separator();

                let previous_provider = self.provider;
                egui::ComboBox::from_id_salt("voodoo_ai_provider")
                    .selected_text(self.provider.label())
                    .show_ui(ui, |ui| {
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

                egui::Grid::new("voodoo_ai_connection_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Endpoint");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.endpoint)
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();

                        ui.label("Model");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.model)
                                .desired_width(f32::INFINITY),
                        );
                        ui.end_row();

                        ui.label("API key");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.api_key)
                                .password(true)
                                .desired_width(f32::INFINITY)
                                .hint_text("Optional for local Ollama"),
                        );
                        ui.end_row();
                    });

                ui.separator();
                ui.label("Agent task");
                ui.add_sized(
                    [ui.available_width(), 170.0],
                    egui::TextEdit::multiline(&mut self.prompt)
                        .hint_text("Example: create a cube, add a physics body, and apply an impulse…"),
                );

                ui.horizontal(|ui| {
                    if ui.button("Copy prompt").clicked() {
                        ctx.copy_text(self.prompt.clone());
                    }
                    if ui.button("Reset example").clicked() {
                        self.prompt = "Create a cube and push it to the right.".into();
                    }
                });

                ui.separator();
                ui.add_enabled(
                    false,
                    egui::Button::new(egui::RichText::new("✦ Generate VM Graph").strong()),
                )
                .on_disabled_hover_text(
                    "Provider transport and the editor graph-apply flow are the next integration step.",
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "The engine-side catalog, operation lowering, validation, and graph materializer are ready. Provider requests, preview, and Apply to VM are not connected yet.",
                        )
                        .weak(),
                    )
                    .wrap(),
                );
                ui.small("API keys are kept only in this window's memory and are not saved to project files.");
            });
        self.open = open;
    }
}
