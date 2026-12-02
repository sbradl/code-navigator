use eframe::egui::{
    Button, ComboBox, Key, PopupCloseBehavior, ScrollArea, TextEdit, Ui, Vec2, WidgetInfo,
    accesskit::Role,
};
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
    /// The recent commits, to pick a specific reference commit from.
    pub commits: &'a [Commit],
    pub restricted: bool,
    pub following_changes: bool,
    pub diff_shown: bool,
    /// How long each step of the last scan and layout took, shown on hovering the status.
    pub timings: &'a str,
    /// What the developer is waiting for, shown with a spinner.
    pub busy: Option<&'a str>,
}

/// The way back up the zoom levels, the reference commit, and buttons for the diff and the editor.
/// The most the commit list takes before it scrolls.
const COMMIT_LIST_HEIGHT: f32 = 320.0;

#[derive(Default)]
pub struct TopBar {
    reference: ReferenceCommit,
    /// Filters the commits, or names one by hash.
    commit: String,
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

    /// Last commit and last push, then a field to filter the commits of the
    /// recent commits or to type a commit hash, then those commits.
    fn show_reference_commit(&mut self, ui: &mut Ui, commits: &[Commit]) -> Option<TopBarAction> {
        let before = self.reference.clone();
        let name = reference_name(&self.reference, commits);
        let dropdown = ComboBox::from_id_salt("reference commit")
            .selected_text(name.clone())
            .width(260.0)
            .height(COMMIT_LIST_HEIGHT + 120.0)
            .truncate()
            // typing in the field must not close the list; choosing closes it
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ui.set_min_width(420.0);
                self.show_latest(ui);
                ui.separator();
                self.show_commit_field(ui);
                self.show_commits(ui, commits);
            })
            .response;
        // no visible label, but one for screen readers
        dropdown.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, "Compare with");
            info.current_text_value = Some(name.clone());
            info
        });
        dropdown.on_hover_text("The commit the diff compares against");
        (self.reference != before).then(|| TopBarAction::Compare(self.reference.clone()))
    }

    fn show_latest(&mut self, ui: &mut Ui) {
        for (reference, name) in [
            (ReferenceCommit::LastCommit, "Last commit"),
            (ReferenceCommit::LastPush, "Last push"),
        ] {
            self.choose(ui, reference, name.to_string());
        }
    }

    /// Enter or Apply takes the text as a commit hash.
    fn show_commit_field(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let field = ui.add(
                TextEdit::singleline(&mut self.commit)
                    .hint_text("filter or commit hash")
                    .desired_width(320.0),
            );
            let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            let valid = ReferenceCommit::is_valid(&self.commit);
            let applied = ui.add_enabled(valid, Button::new("Apply")).clicked();
            if let Ok(typed) = ReferenceCommit::specific(&self.commit) {
                if entered || applied {
                    self.reference = typed;
                    ui.close();
                }
            }
        });
    }

    /// In a list as tall as all commits need, up to a limit, so filtering
    /// does not shrink the dropdown, which would then not grow back.
    fn show_commits(&mut self, ui: &mut Ui, commits: &[Commit]) {
        let row = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
        let height = (commits.len() as f32 * row).min(COMMIT_LIST_HEIGHT);
        let matching: Vec<&Commit> = commits
            .iter()
            .filter(|commit| commit.matches(&self.commit))
            .collect();
        ScrollArea::vertical()
            .min_scrolled_height(height)
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for commit in matching {
                    let specific = ReferenceCommit::Specific(commit.hash.clone());
                    self.choose(ui, specific, commit.label());
                }
            });
    }

    fn choose(&mut self, ui: &mut Ui, reference: ReferenceCommit, name: String) {
        if ui
            .selectable_value(&mut self.reference, reference, name)
            .clicked()
        {
            ui.close();
        }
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

/// A commit by short hash and message.
fn reference_name(reference: &ReferenceCommit, commits: &[Commit]) -> String {
    match reference {
        ReferenceCommit::LastCommit => "Last commit".to_string(),
        ReferenceCommit::LastPush => "Last push".to_string(),
        ReferenceCommit::Specific(hash) => {
            let short = hash.get(..7).unwrap_or(hash);
            match commits.iter().find(|commit| &commit.hash == hash) {
                Some(commit) => format!("{short}  {}", commit.message),
                None => short.to_string(),
            }
        }
    }
}
