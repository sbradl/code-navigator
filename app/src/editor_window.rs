use eframe::egui::{Align2, Button, Context, Pos2, TextEdit, Ui, Window};
use use_cases::Editor;

/// Lets the developer pick a preset editor or type a custom command.
#[derive(Default)]
pub struct EditorWindow {
    open: bool,
    /// Where the window's top right corner goes when it opens; it can be moved after.
    place_at: Option<Pos2>,
    chosen: Option<Editor>,
    custom: String,
}

impl EditorWindow {
    pub fn open(&mut self, current: &Editor, top_right: Pos2) {
        self.open = true;
        self.place_at = Some(top_right);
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
        let mut window = Window::new("Editor")
            .open(&mut open)
            .pivot(Align2::RIGHT_TOP);
        if let Some(top_right) = self.place_at.take() {
            window = window.current_pos(top_right);
        }
        window.show(ctx, |ui| {
            self.show_presets(ui);
            self.show_custom_command(ui);
            saved = self.show_save(ui);
        });
        self.open = open && saved.is_none();
        saved
    }

    fn show_presets(&mut self, ui: &mut Ui) {
        for preset in Editor::presets() {
            let is_chosen = self.chosen.as_ref() == Some(&preset);
            if ui
                .radio(is_chosen, format!("{}   ({})", preset.name, preset.command))
                .clicked()
            {
                self.chosen = Some(preset);
            }
        }
    }

    fn show_custom_command(&mut self, ui: &mut Ui) {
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
    }

    /// The chosen editor, once the developer saves it.
    fn show_save(&self, ui: &mut Ui) -> Option<Editor> {
        let editor = self
            .chosen
            .clone()
            .or_else(|| Editor::custom(&self.custom).ok());
        let clicked = ui
            .add_enabled(editor.is_some(), Button::new("Save"))
            .clicked();
        editor.filter(|_| clicked)
    }
}
