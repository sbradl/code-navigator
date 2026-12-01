use eframe::egui::{Button, Context, TextEdit, Window};
use use_cases::Editor;

/// Lets the developer pick a preset editor or type a custom command.
#[derive(Default)]
pub struct EditorWindow {
    open: bool,
    chosen: Option<Editor>,
    custom: String,
}

impl EditorWindow {
    pub fn open(&mut self, current: &Editor) {
        self.open = true;
        self.custom = match current.is_custom() {
            true => current.command.clone(),
            false => String::new(),
        };
        self.chosen = Some(current.clone()).filter(|editor| !editor.is_custom());
    }

    /// The editor the developer saved, if they did so this frame.
    pub fn show(&mut self, ctx: &Context) -> Option<Editor> {
        let mut saved = None;
        let mut open = self.open;
        Window::new("Editor").open(&mut open).show(ctx, |ui| {
            for preset in Editor::presets() {
                let is_chosen = self.chosen.as_ref() == Some(&preset);
                if ui
                    .radio(is_chosen, format!("{}   ({})", preset.name, preset.command))
                    .clicked()
                {
                    self.chosen = Some(preset);
                }
            }
            if ui
                .radio(
                    self.chosen.is_none(),
                    "Custom command, with {file} and {line}",
                )
                .clicked()
            {
                self.chosen = None;
            }
            ui.add(TextEdit::singleline(&mut self.custom).hint_text("vim +{line} {file}"));
            let editor = self
                .chosen
                .clone()
                .or_else(|| Editor::custom(&self.custom).ok());
            if ui
                .add_enabled(editor.is_some(), Button::new("Save"))
                .clicked()
            {
                saved = editor;
            }
        });
        self.open = open && saved.is_none();
        saved
    }
}
