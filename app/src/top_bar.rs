use eframe::egui::{
    Align, Button, ComboBox, Key, Layout, Painter, PopupCloseBehavior, Pos2, Response, ScrollArea,
    Sense, Shape, Stroke, TextEdit, Ui, Vec2, WidgetInfo, accesskit::Role,
};
use use_cases::{Commit, NodeId, ReferenceCommit};

#[derive(Debug, PartialEq)]
pub enum TopBarAction {
    /// Move the view onto the node, or onto the whole graph.
    ZoomTo(Option<NodeId>),
    Compare(ReferenceCommit),
    /// The diff of the selected nodes.
    ShowDiff,
    /// End a restriction to some nodes.
    ShowAll,
    /// Opens the editor settings, their top right corner at the point given: below the cog.
    ChooseEditor(Pos2),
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
            if ui
                .button("Zoom to fit")
                .on_hover_text("Zooms out until the whole graph fits the window")
                .clicked()
            {
                actions.push(TopBarAction::ZoomTo(None));
            }
            actions.extend(show_buttons(ui, state));
            if let Some(busy) = state.busy {
                ui.spinner();
                ui.label(busy);
            }
            ui.label(status).on_hover_text(state.timings);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let cog = cog_button(ui);
                if cog.clicked() {
                    let below = cog.rect.right_bottom() + Vec2::new(0.0, 6.0);
                    actions.push(TopBarAction::ChooseEditor(below));
                }
            });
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

/// A button with a drawn cog: the bundled fonts have no cog glyph on every platform.
fn cog_button(ui: &mut Ui) -> Response {
    let size = Vec2::splat(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Editor..."));
    let visuals = ui.style().interact(&response);
    let painter = ui.painter();
    painter.rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
    draw_cog(painter, rect.center(), size.y * 0.36, visuals.fg_stroke);
    response.on_hover_text("Editor settings")
}

/// Eight teeth around a ring with a hole.
fn draw_cog(painter: &Painter, center: Pos2, radius: f32, stroke: Stroke) {
    let teeth = 8;
    let outline: Vec<Pos2> = (0..teeth * 4)
        .map(|corner| {
            let angle = corner as f32 / (teeth * 4) as f32 * std::f32::consts::TAU;
            let tip = matches!(corner % 4, 1 | 2);
            let reach = if tip { radius } else { radius * 0.72 };
            center + Vec2::angled(angle) * reach
        })
        .collect();
    painter.add(Shape::closed_line(outline, stroke));
    painter.circle_stroke(center, radius * 0.3, stroke);
}

fn show_follow_changes(ui: &mut Ui, following: bool) -> Option<TopBarAction> {
    ui.selectable_label(following, "Follow changes")
        .on_hover_text("Shows only the changed nodes and keeps them in view as they change")
        .clicked()
        .then_some(TopBarAction::FollowChanges(!following))
}

fn show_buttons(ui: &mut Ui, state: State<'_>) -> Vec<TopBarAction> {
    let mut buttons = Vec::new();
    if state.selected > 0 {
        let label = format!("Show diff of {} selected", state.selected);
        buttons.push((label, TopBarAction::ShowDiff));
    }
    if state.restricted {
        buttons.push(("Show all nodes".to_string(), TopBarAction::ShowAll));
    }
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
