use eframe::egui::{Color32, Label, Pos2, Rect, Sense, Ui, Vec2, pos2};
use use_cases::{GraphViewModel, NodeViewModel};

pub struct GraphRenderer {
    view_model: GraphViewModel,
}

impl GraphRenderer {
    pub fn new(view_model: GraphViewModel) -> Self {
        Self { view_model }
    }

    pub fn show(&self, ui: &mut Ui) {
        if self.view_model.nodes.is_empty() {
            ui.label("No nodes found");
        } else {
            self.show_graph(ui);
        }
    }

    fn show_graph(&self, ui: &mut Ui) {
        let (area, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let fit = Fit::new(self.bounds(), area);
        for node in &self.view_model.nodes {
            show_node(ui, node, &fit);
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
}

fn circle_bounds(node: &NodeViewModel) -> Rect {
    Rect::from_center_size(pos2(node.x, node.y), Vec2::splat(2.0 * node.radius))
}

fn show_node(ui: &mut Ui, node: &NodeViewModel, fit: &Fit) {
    let center = fit.to_screen(pos2(node.x, node.y));
    let radius = node.radius * fit.scale;
    let [red, green, blue] = node.color;
    ui.painter()
        .circle_filled(center, radius, Color32::from_rgb(red, green, blue));
    let circle = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
    let label = ui.put(circle, Label::new(&node.name));
    if let Some(error) = &node.error {
        label.on_hover_text(error);
    }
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
    use use_cases::NodeViewModel;

    #[test]
    fn shows_a_hint_when_there_are_no_nodes() {
        let renderer = GraphRenderer::new(GraphViewModel::default());

        let harness = Harness::new_ui(|ui| renderer.show(ui));

        assert!(harness.query_by_label("No nodes found").is_some());
    }

    #[test]
    fn shows_the_names_of_the_nodes() {
        let renderer = GraphRenderer::new(GraphViewModel {
            nodes: vec![node("shop", 62.5), node("billing", -62.5)],
        });

        let harness = Harness::new_ui(|ui| renderer.show(ui));

        assert!(harness.query_by_label("shop").is_some());
        assert!(harness.query_by_label("billing").is_some());
        assert!(harness.query_by_label("No nodes found").is_none());
    }

    #[test]
    fn shows_the_error_of_a_node_as_a_tooltip_on_hover() {
        let renderer = GraphRenderer::new(GraphViewModel {
            nodes: vec![NodeViewModel {
                color: [200, 40, 40],
                error: Some("permission denied".to_string()),
                ..node("billing", 0.0)
            }],
        });
        let mut harness = Harness::new_ui(|ui| renderer.show(ui));
        assert!(harness.query_by_label("permission denied").is_none());

        harness.get_by_label("billing").hover();
        harness.run();

        assert!(harness.query_by_label("permission denied").is_some());
    }

    fn node(name: &str, x: f32) -> NodeViewModel {
        NodeViewModel {
            name: name.to_string(),
            x,
            y: 0.0,
            radius: 50.0,
            color: [40, 90, 60],
            error: None,
        }
    }
}
