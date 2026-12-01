use std::rc::Rc;

use crate::{Editor, EditorSettings};

pub struct ChooseEditorUseCase {
    settings: Rc<dyn EditorSettings>,
}

impl ChooseEditorUseCase {
    pub fn new(settings: Rc<dyn EditorSettings>) -> Self {
        Self { settings }
    }

    /// The error says why the choice could not be remembered.
    pub fn handle(&self, editor: &Editor) -> Result<(), String> {
        self.settings.save(editor)
    }

    /// The editor chosen last time, or the first preset.
    pub fn current(&self) -> Editor {
        self.settings.load().unwrap_or_default()
    }
}
