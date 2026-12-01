use eframe::egui::{Color32, RichText, ScrollArea, TextStyle, Ui};

const ADDED: Color32 = Color32::from_rgb(80, 180, 80);
const REMOVED: Color32 = Color32::from_rgb(220, 80, 80);
const HUNK: Color32 = Color32::from_rgb(90, 150, 230);

/// Shows the diff text, coloured by line; only the visible lines are laid out, so large diffs stay fast.
/// True when the developer closes it.
pub fn show_diff(ui: &mut Ui, text: &str) -> bool {
    let close = ui.button("Close diff").clicked();
    if text.is_empty() {
        ui.label("No changes");
        return close;
    }
    let lines: Vec<&str> = text.lines().collect();
    let row_height = ui.text_style_height(&TextStyle::Monospace);
    ScrollArea::both()
        .auto_shrink(false)
        .show_rows(ui, row_height, lines.len(), |ui, rows| {
            for line in &lines[rows] {
                ui.label(coloured(line));
            }
        });
    close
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
