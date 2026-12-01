use eframe::egui::{
    Align2, Color32, FontId, Label, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, Vec2,
    pos2,
};
use use_cases::{DependencyViewModel, GraphViewModel, NodeViewModel};

const LINE_COLOR: Color32 = Color32::from_gray(140);
const SELECTION_COLOR: Color32 = Color32::from_rgb(240, 220, 80);
const ARROW_LENGTH: f32 = 10.0;

/// What the developer did with the graph.
#[derive(Debug, PartialEq)]
pub enum GraphAction {
    Select { node: usize, adding: bool },
    ClearSelection,
    ZoomIn(usize),
    OpenEditor(usize),
    ShowDiff(usize),
}

pub struct GraphRenderer {
    view_model: GraphViewModel,
}

impl GraphRenderer {
    pub fn new(view_model: GraphViewModel) -> Self {
        Self { view_model }
    }

    pub fn show(&self, ui: &mut Ui, selected: &[usize]) -> Vec<GraphAction> {
        let mut actions = Vec::new();
        if self.view_model.nodes.is_empty() {
            ui.label("No nodes found");
        } else {
            self.show_graph(ui, selected, &mut actions);
        }
        actions
    }

    fn show_graph(&self, ui: &mut Ui, selected: &[usize], actions: &mut Vec<GraphAction>) {
        let (area, background) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        if background.clicked() {
            actions.push(GraphAction::ClearSelection);
        }
        let fit = Fit::new(self.bounds(), area);
        for dependency in &self.view_model.dependencies {
            self.show_dependency(ui, dependency, &fit);
        }
        for node in &self.view_model.nodes {
            let response = show_node(ui, node, &fit, selected.contains(&node.id));
            actions.extend(node_actions(&response, node));
        }
    }

    /// The bounding box of all circles, in graph units.
    fn bounds(&self) -> Rect {
        self.view_model
            .nodes
            .iter()
            .map(circle_bounds)
            .fold(Rect::NOTHING, |bounds, circle| bounds.union(circle))
    }

    /// A line from circle edge to circle edge with an arrow at the node depended on;
    /// lines both ways between two nodes sit side by side.
    fn show_dependency(&self, ui: &Ui, dependency: &DependencyViewModel, fit: &Fit) {
        let (from, to) = (
            &self.view_model.nodes[dependency.from],
            &self.view_model.nodes[dependency.to],
        );
        let (start, end) = (
            fit.to_screen(pos2(from.x, from.y)),
            fit.to_screen(pos2(to.x, to.y)),
        );
        let direction = (end - start).normalized();
        let beside = direction.rot90() * 3.0;
        let start = start + direction * from.radius * fit.scale + beside;
        let end = end - direction * to.radius * fit.scale + beside;
        let painter = ui.painter();
        painter.line_segment([start, end], Stroke::new(dependency.width, LINE_COLOR));
        let back = end - direction * ARROW_LENGTH;
        let side = direction.rot90() * (ARROW_LENGTH / 2.0 + dependency.width);
        painter.add(Shape::convex_polygon(
            vec![end, back + side, back - side],
            LINE_COLOR,
            Stroke::NONE,
        ));
        if dependency.count > 1 {
            let middle = start + (end - start) / 2.0 + beside * 4.0;
            painter.text(
                middle,
                Align2::CENTER_CENTER,
                dependency.count.to_string(),
                FontId::proportional(12.0),
                LINE_COLOR,
            );
        }
    }
}

fn circle_bounds(node: &NodeViewModel) -> Rect {
    Rect::from_center_size(pos2(node.x, node.y), Vec2::splat(2.0 * node.radius))
}

fn show_node(ui: &mut Ui, node: &NodeViewModel, fit: &Fit, selected: bool) -> Response {
    let center = fit.to_screen(pos2(node.x, node.y));
    let radius = node.radius * fit.scale;
    let [red, green, blue] = node.color;
    let outline = match selected {
        true => Stroke::new(3.0, SELECTION_COLOR),
        false => Stroke::NONE,
    };
    ui.painter()
        .circle(center, radius, Color32::from_rgb(red, green, blue), outline);
    let circle = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
    let area = ui.interact(
        circle,
        ui.scope_id().with(("node", node.id)),
        Sense::click(),
    );
    // the hover text sits on the name: on the bare circle it would become the circle's accessible name
    let label = ui
        .put(
            circle,
            Label::new(&node.name)
                .sense(Sense::click())
                .selectable(false),
        )
        .on_hover_text(hover_text(node));
    if let Some(detail) = &node.detail {
        let below =
            Rect::from_center_size(center + Vec2::new(0.0, 16.0), Vec2::new(2.0 * radius, 14.0));
        ui.put(
            below,
            Label::new(RichText::new(detail).small()).selectable(false),
        );
    }
    area | label
}

/// Why a node is red, or how busy it is.
fn hover_text(node: &NodeViewModel) -> String {
    match &node.error {
        Some(error) => error.clone(),
        None => format!("{} incoming dependencies", node.incoming),
    }
}

/// A click selects, a click with Ctrl adds to the selection, a double click zooms in;
/// the right-click menu offers all of it.
fn node_actions(response: &Response, node: &NodeViewModel) -> Vec<GraphAction> {
    let mut actions = Vec::new();
    if response.clicked() {
        let adding = response.ctx.input(|input| input.modifiers.command);
        actions.push(GraphAction::Select {
            node: node.id,
            adding,
        });
    }
    if response.double_clicked() && node.has_children {
        actions.push(GraphAction::ZoomIn(node.id));
    }
    response.context_menu(|ui| actions.extend(menu(ui, node)));
    actions
}

fn menu(ui: &mut Ui, node: &NodeViewModel) -> Option<GraphAction> {
    let mut chosen = None;
    if node.has_children && ui.button("Zoom in").clicked() {
        chosen = Some(GraphAction::ZoomIn(node.id));
    }
    if node.detail.is_some() && ui.button("Open in editor").clicked() {
        chosen = Some(GraphAction::OpenEditor(node.id));
    }
    if node.changed && ui.button("Show diff").clicked() {
        chosen = Some(GraphAction::ShowDiff(node.id));
    }
    chosen
}

/// Maps graph units onto the screen so the graph fits the area, centered.
struct Fit {
    scale: f32,
    graph_center: Pos2,
    area_center: Pos2,
}

impl Fit {
    fn new(bounds: Rect, area: Rect) -> Self {
        let scale = (area.width() / bounds.width()).min(area.height() / bounds.height());
        Self {
            scale,
            graph_center: bounds.center(),
            area_center: area.center(),
        }
    }

    fn to_screen(&self, point: Pos2) -> Pos2 {
        self.area_center + (point - self.graph_center) * self.scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn shows_a_hint_when_there_are_no_nodes() {
        let renderer = GraphRenderer::new(GraphViewModel::default());

        let harness = Harness::new_ui(|ui| {
            renderer.show(ui, &[]);
        });

        assert!(harness.query_by_label("No nodes found").is_some());
    }

    #[test]
    fn shows_the_names_and_source_locations_of_the_nodes() {
        let renderer = GraphRenderer::new(two_nodes());

        let harness = Harness::new_ui(|ui| {
            renderer.show(ui, &[]);
        });

        assert!(harness.query_by_label("shop").is_some());
        assert!(harness.query_by_label("billing").is_some());
        assert!(harness.query_by_label("src/Billing.cs:3").is_some());
        assert!(harness.query_by_label("No nodes found").is_none());
    }

    #[test]
    fn shows_the_error_of_a_node_as_a_tooltip_on_hover() {
        let renderer = GraphRenderer::new(GraphViewModel {
            nodes: vec![NodeViewModel {
                color: [200, 40, 40],
                error: Some("permission denied".to_string()),
                ..node(0, "billing", 0.0)
            }],
            dependencies: Vec::new(),
        });
        let mut harness = Harness::new_ui(|ui| {
            renderer.show(ui, &[]);
        });
        assert!(harness.query_by_label("permission denied").is_none());

        harness.get_by_label("billing").hover();
        harness.run();

        assert!(harness.query_by_label("permission denied").is_some());
    }

    fn actions_after(act: impl FnOnce(&mut Harness)) -> Vec<GraphAction> {
        let renderer = GraphRenderer::new(two_nodes());
        let actions = Rc::new(RefCell::new(Vec::new()));
        let recorded = actions.clone();
        let mut harness =
            Harness::new_ui(move |ui| recorded.borrow_mut().extend(renderer.show(ui, &[])));
        act(&mut harness);
        harness.run();
        drop(harness);
        actions.take()
    }

    #[test]
    fn a_click_selects_the_node() {
        let actions = actions_after(|harness| harness.get_by_label("shop").click());

        assert!(actions.contains(&GraphAction::Select {
            node: 7,
            adding: false
        }));
    }

    #[test]
    fn the_right_click_menu_zooms_in_and_opens_the_editor() {
        let zoom = actions_after(|harness| {
            harness.get_by_label("shop").click_secondary();
            harness.run();
            harness.get_by_label("Zoom in").click();
        });
        let open = actions_after(|harness| {
            harness.get_by_label("billing").click_secondary();
            harness.run();
            harness.get_by_label("Open in editor").click();
        });

        assert!(zoom.contains(&GraphAction::ZoomIn(7)));
        assert!(open.contains(&GraphAction::OpenEditor(8)));
    }

    fn two_nodes() -> GraphViewModel {
        GraphViewModel {
            nodes: vec![
                NodeViewModel {
                    has_children: true,
                    ..node(7, "shop", 62.5)
                },
                NodeViewModel {
                    detail: Some("src/Billing.cs:3".to_string()),
                    ..node(8, "billing", -62.5)
                },
            ],
            dependencies: vec![DependencyViewModel {
                from: 0,
                to: 1,
                count: 4,
                width: 4.0,
            }],
        }
    }

    fn node(id: usize, name: &str, x: f32) -> NodeViewModel {
        NodeViewModel {
            id,
            name: name.to_string(),
            x,
            radius: 50.0,
            color: [40, 90, 60],
            ..NodeViewModel::default()
        }
    }
}
