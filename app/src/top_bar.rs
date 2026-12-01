use eframe::egui::{Button, ComboBox, TextEdit, Ui};
use use_cases::ReferenceCommit;

#[derive(Debug, PartialEq)]
pub enum TopBarAction {
    /// Move the view onto the node, or onto the whole graph.
    ZoomTo(Option<usize>),
    Compare(ReferenceCommit),
    ShowDiff,
    ChooseEditor,
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    LastCommit,
    LastPush,
    Specific,
}

/// The way back up the zoom levels, the reference commit, and buttons for the diff and the editor.
pub struct TopBar {
    choice: Choice,
    commit: String,
}

impl Default for TopBar {
    fn default() -> Self {
        Self {
            choice: Choice::LastCommit,
            commit: String::new(),
        }
    }
}

impl TopBar {
    /// `path` names the nodes around the middle of the view, from the top level down.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        path: &[(usize, String)],
        status: &str,
        selected: usize,
    ) -> Vec<TopBarAction> {
        let mut actions = Vec::new();
        ui.horizontal(|ui| show_path(ui, path, &mut actions));
        ui.horizontal(|ui| {
            actions.extend(self.show_reference_commit(ui));
            let diff_button = match selected {
                0 => "Show diff".to_string(),
                count => format!("Show diff of {count} selected"),
            };
            if ui.button(diff_button).clicked() {
                actions.push(TopBarAction::ShowDiff);
            }
            if ui.button("Editor...").clicked() {
                actions.push(TopBarAction::ChooseEditor);
            }
            ui.label(status);
        });
        actions
    }

    fn show_reference_commit(&mut self, ui: &mut Ui) -> Option<TopBarAction> {
        let before = self.choice;
        ComboBox::from_label("Compare with")
            .selected_text(choice_name(self.choice))
            .show_ui(ui, |ui| {
                for choice in [Choice::LastCommit, Choice::LastPush, Choice::Specific] {
                    ui.selectable_value(&mut self.choice, choice, choice_name(choice));
                }
            });
        match self.choice {
            Choice::Specific => self.show_specific_commit(ui),
            Choice::LastCommit if before != self.choice => {
                Some(TopBarAction::Compare(ReferenceCommit::LastCommit))
            }
            Choice::LastPush if before != self.choice => {
                Some(TopBarAction::Compare(ReferenceCommit::LastPush))
            }
            _ => None,
        }
    }

    fn show_specific_commit(&mut self, ui: &mut Ui) -> Option<TopBarAction> {
        ui.add(
            TextEdit::singleline(&mut self.commit)
                .hint_text("commit")
                .desired_width(90.0),
        );
        let apply = ui.add_enabled(
            ReferenceCommit::is_valid(&self.commit),
            Button::new("Apply"),
        );
        let commit = ReferenceCommit::specific(&self.commit)
            .ok()
            .filter(|_| apply.clicked());
        commit.map(TopBarAction::Compare)
    }
}

fn show_path(ui: &mut Ui, path: &[(usize, String)], actions: &mut Vec<TopBarAction>) {
    if ui.link("All nodes").clicked() {
        actions.push(TopBarAction::ZoomTo(None));
    }
    for (index, (node, name)) in path.iter().enumerate() {
        ui.label("›");
        let is_last = index + 1 == path.len();
        if is_last {
            ui.strong(name);
        } else if ui.link(name).clicked() {
            actions.push(TopBarAction::ZoomTo(Some(*node)));
        }
    }
}

fn choice_name(choice: Choice) -> &'static str {
    match choice {
        Choice::LastCommit => "Last commit",
        Choice::LastPush => "Last push",
        Choice::Specific => "Specific commit",
    }
}
