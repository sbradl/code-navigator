use eframe::egui::{Color32, ComboBox, RichText, ScrollArea, TextStyle, Ui};
use use_cases::{Diff, Graph, NodeId};

const ADDED: Color32 = Color32::from_rgb(80, 180, 80);
const REMOVED: Color32 = Color32::from_rgb(220, 80, 80);
const HUNK: Color32 = Color32::from_rgb(90, 150, 230);
const ALL_CHANGES: &str = "All changes";
const TOGGLE_ROOM: f32 = 44.0;

/// The live diff, narrowed to nodes and to a file or folder. Open from the start.
pub struct DiffPanel {
    pub open: bool,
    nodes: Vec<NodeId>,
    path: Option<String>,
    /// The text for the current diff and filters; `None` once either changed.
    text: Option<String>,
}

impl Default for DiffPanel {
    fn default() -> Self {
        Self {
            open: true,
            nodes: Vec::new(),
            path: None,
            text: None,
        }
    }
}

impl DiffPanel {
    /// Opens the panel on the changes of `nodes` in `path`; all changes when both are empty.
    pub fn show_nodes(&mut self, nodes: Vec<NodeId>, path: Option<String>) {
        self.open = true;
        self.nodes = nodes;
        self.path = path;
        self.refresh();
    }

    /// The diff or the graph changed.
    pub fn refresh(&mut self) {
        self.text = None;
    }

    /// A new scan numbers the nodes anew.
    pub fn renumber(&mut self, same: impl Fn(&[NodeId]) -> Vec<NodeId>) {
        self.nodes = same(&self.nodes);
        self.refresh();
    }

    pub fn show(&mut self, ui: &mut Ui, graph: Option<&Graph>, diff: Option<&Diff>) {
        let (Some(graph), Some(diff)) = (graph, diff) else {
            ui.label("Looking for changes...");
            return;
        };
        self.show_filters(ui, diff);
        let text = self
            .text
            .get_or_insert_with(|| text_of(graph, diff, &self.nodes, self.path.as_deref()));
        show_lines(ui, text);
    }

    fn show_filters(&mut self, ui: &mut Ui, diff: &Diff) {
        ui.horizontal(|ui| {
            let before = self.path.clone();
            self.show_path_choice(ui, diff);
            if !self.nodes.is_empty()
                && ui
                    .button(format!("{} nodes only - show all", self.nodes.len()))
                    .clicked()
            {
                self.nodes.clear();
                self.refresh();
            }
            if before != self.path {
                self.refresh();
            }
        });
    }

    fn show_path_choice(&mut self, ui: &mut Ui, diff: &Diff) {
        let shown = self.path.as_deref().unwrap_or(ALL_CHANGES).to_string();
        ComboBox::from_label("File or folder")
            .selected_text(shown)
            .width(300.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.path, None, ALL_CHANGES);
                for path in diff.paths() {
                    ui.selectable_value(&mut self.path, Some(path.clone()), path);
                }
            });
    }
}

fn text_of(graph: &Graph, diff: &Diff, nodes: &[NodeId], path: Option<&str>) -> String {
    match path {
        Some(path) => diff.at(path).text_for(graph, nodes),
        None => diff.text_for(graph, nodes),
    }
}

/// Coloured by line; only the visible lines are laid out, so large diffs stay fast.
fn show_lines(ui: &mut Ui, text: &str) {
    if text.is_empty() {
        ui.label("No changes");
        return;
    }
    let lines: Vec<&str> = text.lines().collect();
    let row_height = ui.text_style_height(&TextStyle::Monospace);
    ScrollArea::both()
        .auto_shrink(false)
        // the window's diff toggle sits in the bottom right corner
        .max_height(ui.available_height() - TOGGLE_ROOM)
        .show_rows(ui, row_height, lines.len(), |ui, rows| {
            for line in &lines[rows] {
                ui.label(coloured(line));
            }
        });
}

fn coloured(line: &str) -> RichText {
    let text = RichText::new(line).monospace();
    match line.chars().next() {
        Some('+') if !line.starts_with("+++") => text.color(ADDED),
        Some('-') if !line.starts_with("---") => text.color(REMOVED),
        Some('@') => text.color(HUNK),
        _ => text,
    }
}
