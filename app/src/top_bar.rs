use eframe::egui::{Button, ComboBox, TextEdit, Ui, Vec2};
use use_cases::{Commit, NodeId, ReferenceCommit};

#[derive(Debug, PartialEq)]
pub enum TopBarAction {
    /// Move the view onto the node, or onto the whole graph.
    ZoomTo(Option<NodeId>),
    Compare(ReferenceCommit),
    ShowDiff,
    HideDiff,
    /// End a restriction to some nodes.
    ShowAll,
    ChooseEditor,
    ExportGraph,
    /// Show only the changed nodes and keep them in view, or stop.
    FollowChanges(bool),
}

/// What the buttons depend on.
#[derive(Clone, Copy)]
pub struct State<'a> {
    pub selected: usize,
    /// The commits of the last week, to pick a specific reference commit from.
    pub commits: &'a [Commit],
    pub restricted: bool,
    pub following_changes: bool,
    pub diff_shown: bool,
    /// How long each step of the last scan and layout took, shown on hovering the status.
    pub timings: &'a str,
    /// What the developer is waiting for, shown with a spinner.
    pub busy: Option<&'a str>,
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
    /// Filters the commits, or names one by hash.
    commit: String,
    picked: Option<Commit>,
}

impl Default for TopBar {
    fn default() -> Self {
        Self {
            choice: Choice::LastCommit,
            commit: String::new(),
            picked: None,
        }
    }
}

impl TopBar {
    /// `path` names the nodes around the middle of the view, from the top level down.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        path: &[(NodeId, String)],
        status: &str,
        state: State<'_>,
    ) -> Vec<TopBarAction> {
        let mut actions = Vec::new();
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.spacing_mut().button_padding = Vec2::new(6.0, 2.0);
        ui.horizontal(|ui| show_path(ui, path, &mut actions));
        ui.horizontal(|ui| {
            actions.extend(self.show_reference_commit(ui, state.commits));
            actions.extend(show_follow_changes(ui, state.following_changes));
            actions.extend(show_buttons(ui, state));
            if let Some(busy) = state.busy {
                ui.spinner();
                ui.label(busy);
            }
            ui.label(status).on_hover_text(state.timings);
        });
        actions
    }

    fn show_reference_commit(&mut self, ui: &mut Ui, commits: &[Commit]) -> Option<TopBarAction> {
        let before = self.choice;
        ComboBox::from_label("Compare with")
            .selected_text(choice_name(self.choice))
            .show_ui(ui, |ui| {
                for choice in [Choice::LastCommit, Choice::LastPush, Choice::Specific] {
                    ui.selectable_value(&mut self.choice, choice, choice_name(choice));
                }
            });
        match self.choice {
            Choice::Specific => self.show_specific_commit(ui, commits),
            Choice::LastCommit if before != self.choice => {
                Some(TopBarAction::Compare(ReferenceCommit::LastCommit))
            }
            Choice::LastPush if before != self.choice => {
                Some(TopBarAction::Compare(ReferenceCommit::LastPush))
            }
            _ => None,
        }
    }

    /// A dropdown of the recent commits that match the text, and the text itself as a commit hash.
    fn show_specific_commit(&mut self, ui: &mut Ui, commits: &[Commit]) -> Option<TopBarAction> {
        ui.add(
            TextEdit::singleline(&mut self.commit)
                .hint_text("filter or commit hash")
                .desired_width(140.0),
        );
        let picked = self.show_commits(ui, commits);
        let apply = ui.add_enabled(
            ReferenceCommit::is_valid(&self.commit),
            Button::new("Apply"),
        );
        let typed = ReferenceCommit::specific(&self.commit)
            .ok()
            .filter(|_| apply.clicked());
        picked.or(typed).map(TopBarAction::Compare)
    }

    fn show_commits(&mut self, ui: &mut Ui, commits: &[Commit]) -> Option<ReferenceCommit> {
        let matching: Vec<&Commit> = commits
            .iter()
            .filter(|commit| commit.matches(&self.commit))
            .collect();
        let shown = match &self.picked {
            Some(commit) => commit.label(),
            None => format!("{} commits of the last week", matching.len()),
        };
        let picked = self.show_commit_list(ui, shown, matching);
        let commit = picked?;
        self.picked = Some(commit.clone());
        ReferenceCommit::specific(&commit.hash).ok()
    }

    /// The commit clicked in the list, if any.
    fn show_commit_list(
        &self,
        ui: &mut Ui,
        shown: String,
        matching: Vec<&Commit>,
    ) -> Option<Commit> {
        let mut picked = None;
        ComboBox::from_label("Commit")
            .selected_text(shown)
            .width(380.0)
            .show_ui(ui, |ui| {
                for commit in matching {
                    if ui
                        .selectable_label(self.picked.as_ref() == Some(commit), commit.label())
                        .clicked()
                    {
                        picked = Some(commit.clone());
                    }
                }
            });
        picked
    }
}

fn show_follow_changes(ui: &mut Ui, following: bool) -> Option<TopBarAction> {
    ui.selectable_label(following, "Follow changes")
        .on_hover_text("Shows only the changed nodes and keeps them in view as they change")
        .clicked()
        .then_some(TopBarAction::FollowChanges(!following))
}

fn show_buttons(ui: &mut Ui, state: State<'_>) -> Vec<TopBarAction> {
    let diff_button = match (state.diff_shown, state.selected) {
        (true, 0) => ("Hide diff".to_string(), TopBarAction::HideDiff),
        (false, 0) => ("Show diff".to_string(), TopBarAction::ShowDiff),
        (_, count) => (
            format!("Show diff of {count} selected"),
            TopBarAction::ShowDiff,
        ),
    };
    let mut buttons = vec![diff_button];
    if state.restricted {
        buttons.push(("Show all nodes".to_string(), TopBarAction::ShowAll));
    }
    buttons.push(("Editor...".to_string(), TopBarAction::ChooseEditor));
    buttons.push(("Export graph...".to_string(), TopBarAction::ExportGraph));
    buttons
        .into_iter()
        .filter(|(label, _)| ui.button(label).clicked())
        .map(|(_, action)| action)
        .collect()
}

fn show_path(ui: &mut Ui, path: &[(NodeId, String)], actions: &mut Vec<TopBarAction>) {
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
