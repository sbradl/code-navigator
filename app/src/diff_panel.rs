use eframe::egui::{
    Color32, ComboBox, FontId, RichText, ScrollArea, Sense, TextFormat, TextStyle, TextWrapMode,
    Ui, Vec2, WidgetInfo, WidgetText, accesskit::Role, pos2, text::LayoutJob,
};

use crate::diff_rows::{DiffRow, LineKind, rows_of};
use use_cases::{Diff, Graph, NodeId};

const ADDED: Color32 = Color32::from_rgb(80, 180, 80);
const REMOVED: Color32 = Color32::from_rgb(220, 80, 80);
const FILE_BAND: Color32 = Color32::from_rgb(40, 46, 58);
const ADDED_BAND: Color32 = Color32::from_rgba_premultiplied(20, 45, 20, 60);
const REMOVED_BAND: Color32 = Color32::from_rgba_premultiplied(55, 20, 20, 60);
const ALL_CHANGES: &str = "All changes";
const TOGGLE_ROOM: f32 = 44.0;

/// The live diff, narrowed to nodes and to a file or folder. Open from the start.
pub struct DiffPanel {
    pub open: bool,
    nodes: Vec<NodeId>,
    path: Option<String>,
    /// The rows for the current diff and filters; `None` once either changed.
    rows: Option<Vec<DiffRow>>,
}

impl Default for DiffPanel {
    fn default() -> Self {
        Self {
            open: true,
            nodes: Vec::new(),
            path: None,
            rows: None,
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
        self.rows = None;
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
        let rows = self.rows.get_or_insert_with(|| {
            rows_of(&text_of(graph, diff, &self.nodes, self.path.as_deref()))
        });
        show_rows(ui, rows);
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
        let dropdown = ComboBox::from_id_salt("file or folder")
            .selected_text(shown.clone())
            .width(300.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.path, None, ALL_CHANGES);
                for path in diff.paths() {
                    ui.selectable_value(&mut self.path, Some(path.clone()), path);
                }
            })
            .response;
        // no visible label, but one for screen readers
        dropdown.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, "File or folder");
            info.current_text_value = Some(shown.clone());
            info
        });
    }
}

fn text_of(graph: &Graph, diff: &Diff, nodes: &[NodeId], path: Option<&str>) -> String {
    match path {
        Some(path) => diff.at(path).text_for(graph, nodes),
        None => diff.text_for(graph, nodes),
    }
}

/// Only the visible rows are laid out, so large diffs stay fast.
fn show_rows(ui: &mut Ui, rows: &[DiffRow]) {
    if rows.is_empty() {
        ui.label("No changes");
        return;
    }
    let row_height = ui.text_style_height(&TextStyle::Monospace) + 4.0;
    ScrollArea::both()
        .auto_shrink(false)
        // the window's diff toggle sits in the bottom right corner
        .max_height(ui.available_height() - TOGGLE_ROOM)
        .show_rows(ui, row_height, rows.len(), |ui, shown| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[shown] {
                show_row(ui, row, row_height);
            }
        });
}

/// A band across the panel, tinted for a file heading and for added and removed lines.
fn show_row(ui: &mut Ui, row: &DiffRow, height: f32) {
    let (text, background) = row_text(ui, row);
    let galley = text.into_galley(
        ui,
        Some(TextWrapMode::Extend),
        f32::INFINITY,
        TextStyle::Monospace,
    );
    let width = ui.available_width().max(galley.size().x + 8.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, spoken(row)));
    ui.painter().rect_filled(rect, 0.0, background);
    let at = pos2(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, ui.visuals().text_color());
}

fn row_text(ui: &Ui, row: &DiffRow) -> (WidgetText, Color32) {
    match row {
        DiffRow::Space => (WidgetText::default(), Color32::TRANSPARENT),
        DiffRow::File {
            path,
            added,
            removed,
        } => (file_heading(ui, path, *added, *removed), FILE_BAND),
        DiffRow::HunkStart(line) => (
            dim(ui, &format!("{:>11}line {line}", "")).into(),
            Color32::TRANSPARENT,
        ),
        DiffRow::Line {
            kind,
            old,
            new,
            code,
        } => (code_line(ui, *kind, *old, *new, code), band_of(*kind)),
    }
}

/// The path, then how many lines were added and removed.
fn file_heading(ui: &Ui, path: &str, added: usize, removed: usize) -> WidgetText {
    let mut job = LayoutJob::default();
    let font = |colour| TextFormat::simple(FontId::proportional(14.0), colour);
    job.append(path, 0.0, font(ui.visuals().strong_text_color()));
    job.append(&format!("+{added}"), 12.0, font(ADDED));
    job.append(&format!("−{removed}"), 6.0, font(REMOVED));
    job.into()
}

/// Old and new line number, then the code.
fn code_line(
    ui: &Ui,
    kind: LineKind,
    old: Option<usize>,
    new: Option<usize>,
    code: &str,
) -> WidgetText {
    let number = |line: Option<usize>| line.map_or(String::new(), |line| line.to_string());
    let mut job = LayoutJob::default();
    let gutter = format!("{:>5}{:>5}  ", number(old), number(new));
    let font = |colour| TextFormat::simple(FontId::monospace(12.0), colour);
    job.append(&gutter, 0.0, font(ui.visuals().weak_text_color()));
    let colour = match kind {
        LineKind::Added => ADDED,
        LineKind::Removed => REMOVED,
        LineKind::Unchanged => ui.visuals().text_color(),
    };
    job.append(code, 0.0, font(colour));
    job.into()
}

fn dim(ui: &Ui, text: &str) -> RichText {
    RichText::new(text)
        .monospace()
        .color(ui.visuals().weak_text_color())
}

/// For screen readers: a line reads as in the diff, `+new`.
fn spoken(row: &DiffRow) -> String {
    match row {
        DiffRow::Space => String::new(),
        DiffRow::File { path, .. } => path.clone(),
        DiffRow::HunkStart(line) => format!("line {line}"),
        DiffRow::Line { kind, code, .. } => {
            let sign = match kind {
                LineKind::Added => '+',
                LineKind::Removed => '-',
                LineKind::Unchanged => ' ',
            };
            format!("{sign}{code}")
        }
    }
}

fn band_of(kind: LineKind) -> Color32 {
    match kind {
        LineKind::Added => ADDED_BAND,
        LineKind::Removed => REMOVED_BAND,
        LineKind::Unchanged => Color32::TRANSPARENT,
    }
}
