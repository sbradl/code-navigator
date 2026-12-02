use eframe::egui::{
    Align2, Color32, FontId, Label, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    Ui, Vec2, pos2,
};
use use_cases::{DependencyViewModel, GraphViewModel, Highlight, NodeId, NodeViewModel};

const LINE_COLOR: Color32 = Color32::from_gray(140);
/// Lines that do not touch the selection, while there is one.
const FADED_LINE_COLOR: Color32 = Color32::from_rgba_premultiplied(30, 30, 30, 30);
const SELECTION_COLOR: Color32 = Color32::from_rgb(240, 220, 80);
const NORMAL_COLOR: [u8; 3] = [40, 90, 60];
const CHANGED_COLOR: [u8; 3] = [200, 120, 20];
const ERROR_COLOR: [u8; 3] = [200, 40, 40];
const ARROW_LENGTH: f32 = 10.0;
/// On screen, a node opens to show its children between these radii, fading from filled to outlined.
const OPEN_START: f32 = 180.0;
const OPEN_END: f32 = 260.0;
/// Smaller nodes show no name.
const NAME_MIN_RADIUS: f32 = 14.0;
/// Names grow with their node, within these sizes in points.
const NAME_SIZES: (f32, f32) = (15.0, 26.0);
const OPEN_NAME_SIZES: (f32, f32) = (16.0, 24.0);
const LINE_COUNT_SIZE: f32 = 14.0;
/// How far one wheel notch (in points) zooms.
const WHEEL_ZOOM: f32 = 0.0015;

/// What the developer did with the graph.
#[derive(Debug, PartialEq)]
pub enum GraphAction {
    Select {
        node: NodeId,
        adding: bool,
    },
    ClearSelection,
    ZoomTo(NodeId),
    /// Show only this node, or the selection it belongs to, and the changes.
    RestrictTo(NodeId),
    OpenEditor(NodeId),
    ShowDiff(NodeId),
}

/// Shows the whole graph with seamless zoom: the mouse wheel zooms around the
/// pointer, dragging pans, and a node shows its children once it is large enough.
pub struct GraphRenderer {
    view_model: GraphViewModel,
    camera: Option<Camera>,
    /// Where the view is gliding to: a node, or `None` for the whole graph. Its camera is
    /// worked out anew every frame, as a new layout may move the node.
    target: Option<Option<NodeId>>,
    lines: Lines,
    /// The open nodes around the middle of the view, from the top level down.
    location: Vec<NodeId>,
    view_size: Vec2,
}

/// `scale` screen points per graph unit; `center` is the graph point in the middle of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    center: Pos2,
    scale: f32,
}

/// The lines between the nodes shown, kept until other nodes show.
#[derive(Default)]
struct Lines {
    shown: Vec<NodeId>,
    dependencies: Vec<DependencyViewModel>,
}

/// The nodes of one frame: open ones show their children, shown ones are drawn filled.
#[derive(Default)]
struct Frame {
    open: Vec<(NodeId, f32)>,
    shown: Vec<NodeId>,
}

impl GraphRenderer {
    pub fn new(view_model: GraphViewModel) -> Self {
        Self {
            view_model,
            camera: None,
            target: None,
            lines: Lines::default(),
            location: Vec::new(),
            view_size: Vec2::splat(600.0),
        }
    }

    /// Keeps the view where it is.
    pub fn replace(&mut self, view_model: GraphViewModel) {
        self.view_model = view_model;
        self.lines = Lines::default();
    }

    pub fn location(&self) -> &[NodeId] {
        &self.location
    }

    /// Moves the view smoothly onto `node`, or onto the whole graph.
    pub fn zoom_to(&mut self, node: Option<NodeId>) {
        self.target = Some(node);
    }

    /// `dependencies` gives the lines between the nodes shown.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        selected: &[NodeId],
        dependencies: &dyn Fn(&[NodeId]) -> Vec<DependencyViewModel>,
    ) -> Vec<GraphAction> {
        if self.view_model.top_level.is_empty() {
            ui.label("No nodes found");
            return Vec::new();
        }
        let (area, background) =
            ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.view_size = area.size();
        self.move_camera(ui, area, &background);
        let camera = self.camera.unwrap_or_else(|| self.camera_on(None));
        let frame = self.frame(camera, area);
        self.update_lines(&frame.shown, dependencies);
        self.location = self.location_at(&frame, camera, area);
        let mut actions = self.draw(ui, &frame, camera, area, selected);
        if background.clicked() {
            actions.push(GraphAction::ClearSelection);
        }
        actions
    }

    fn move_camera(&mut self, ui: &Ui, area: Rect, background: &Response) {
        let mut camera = self.camera.unwrap_or_else(|| self.camera_on(None));
        let (wheel, pinch) = ui.input(|input| (input.smooth_scroll_delta.y, input.zoom_delta()));
        let factor = pinch * (wheel * WHEEL_ZOOM).exp();
        if background.contains_pointer() && factor != 1.0 {
            let pointer = ui
                .input(|input| input.pointer.hover_pos())
                .unwrap_or(area.center());
            camera = camera.zoomed(factor, pointer, area);
            self.target = None;
        }
        if background.dragged() {
            camera.center -= background.drag_delta() / camera.scale;
            self.target = None;
        }
        if let Some(node) = self.target {
            let target = self.camera_on(node);
            camera = camera.toward(target);
            self.target = (camera != target).then_some(node);
            ui.ctx().request_repaint();
        }
        self.camera = Some(camera);
    }

    /// The camera showing `node`, or the whole graph, with a small margin.
    fn camera_on(&self, node: Option<NodeId>) -> Camera {
        let bounds = match node {
            Some(node) => circle(&self.view_model.nodes[node]),
            None => self.bounds(),
        };
        let size = self.view_size;
        Camera {
            center: bounds.center(),
            scale: (size.x / bounds.width()).min(size.y / bounds.height()) * 0.95,
        }
    }

    fn bounds(&self) -> Rect {
        self.view_model
            .top_level
            .iter()
            .map(|node| circle(&self.view_model.nodes[*node]))
            .fold(Rect::NOTHING, |bounds, circle| bounds.union(circle))
    }

    fn frame(&self, camera: Camera, area: Rect) -> Frame {
        let mut frame = Frame::default();
        for node in &self.view_model.top_level {
            self.visit(*node, camera, area, &mut frame);
        }
        frame
    }

    /// Nodes outside the view still count for the lines, but are not opened.
    fn visit(&self, node: NodeId, camera: Camera, area: Rect, frame: &mut Frame) {
        let view_model = &self.view_model.nodes[node];
        let radius = view_model.radius * camera.scale;
        let visible = area
            .expand(radius)
            .contains(camera.to_screen(pos2(view_model.x, view_model.y), area));
        if !visible || view_model.children.is_empty() || radius < OPEN_START {
            frame.shown.push(node);
            return;
        }
        frame.open.push((
            node,
            ((radius - OPEN_START) / (OPEN_END - OPEN_START)).clamp(0.0, 1.0),
        ));
        for child in &view_model.children {
            self.visit(*child, camera, area, frame);
        }
    }

    fn update_lines(
        &mut self,
        shown: &[NodeId],
        dependencies: &dyn Fn(&[NodeId]) -> Vec<DependencyViewModel>,
    ) {
        if self.lines.shown != shown {
            self.lines = Lines {
                shown: shown.to_vec(),
                dependencies: dependencies(shown),
            };
        }
    }

    /// The deepest open node holding the middle of the view, and those above it.
    fn location_at(&self, frame: &Frame, camera: Camera, area: Rect) -> Vec<NodeId> {
        frame
            .open
            .iter()
            .map(|(node, _)| *node)
            .filter(|node| {
                let view_model = &self.view_model.nodes[*node];
                let center = camera.to_screen(pos2(view_model.x, view_model.y), area);
                center.distance(area.center()) <= view_model.radius * camera.scale
            })
            .collect()
    }

    fn draw(
        &self,
        ui: &mut Ui,
        frame: &Frame,
        camera: Camera,
        area: Rect,
        selected: &[NodeId],
    ) -> Vec<GraphAction> {
        let mut actions = self.draw_open_nodes(ui, frame, camera, area, selected);
        self.draw_lines(&ui.painter_at(area), camera, area, selected);
        actions.extend(self.draw_shown_nodes(ui, frame, camera, area, selected));
        actions
    }

    fn draw_open_nodes(
        &self,
        ui: &mut Ui,
        frame: &Frame,
        camera: Camera,
        area: Rect,
        selected: &[NodeId],
    ) -> Vec<GraphAction> {
        let mut actions = Vec::new();
        for (node, openness) in &frame.open {
            let view_model = &self.view_model.nodes[*node];
            let response = draw_open_node(
                ui,
                view_model,
                camera,
                area,
                *openness,
                selected.contains(node),
            );
            actions.extend(node_actions(&response, view_model));
        }
        actions
    }

    /// Lines that do not touch the selection, or a node inside it, fade.
    fn draw_lines(&self, painter: &Painter, camera: Camera, area: Rect, selected: &[NodeId]) {
        let focus = self.beneath(selected);
        for line in &self.lines.dependencies {
            let touches_focus = focus.contains(&line.from) || focus.contains(&line.to);
            let colour = match focus.is_empty() || touches_focus {
                true => LINE_COLOR,
                false => FADED_LINE_COLOR,
            };
            self.draw_line(painter, line, camera, area, colour);
        }
    }

    fn draw_shown_nodes(
        &self,
        ui: &mut Ui,
        frame: &Frame,
        camera: Camera,
        area: Rect,
        selected: &[NodeId],
    ) -> Vec<GraphAction> {
        let mut actions = Vec::new();
        for node in &frame.shown {
            let view_model = &self.view_model.nodes[*node];
            if let Some(response) = draw_node(
                ui,
                view_model,
                camera,
                area,
                selected.contains(node),
                self.incoming(*node),
            ) {
                actions.extend(node_actions(&response, view_model));
            }
        }
        actions
    }

    /// `nodes` and every node inside them.
    fn beneath(&self, nodes: &[NodeId]) -> std::collections::HashSet<NodeId> {
        let mut found = std::collections::HashSet::new();
        let mut waiting = nodes.to_vec();
        while let Some(node) = waiting.pop() {
            if found.insert(node) {
                waiting.extend(&self.view_model.nodes[node].children);
            }
        }
        found
    }

    fn incoming(&self, node: NodeId) -> usize {
        self.lines
            .dependencies
            .iter()
            .filter(|line| line.to == node)
            .map(|line| line.count)
            .sum()
    }

    /// From circle edge to circle edge, with an arrow at the node depended on;
    /// lines both ways between two nodes sit side by side.
    fn draw_line(
        &self,
        painter: &Painter,
        line: &DependencyViewModel,
        camera: Camera,
        area: Rect,
        colour: Color32,
    ) {
        let from = &self.view_model.nodes[line.from];
        let to = &self.view_model.nodes[line.to];
        let start = camera.to_screen(pos2(from.x, from.y), area);
        let end = camera.to_screen(pos2(to.x, to.y), area);
        let direction = (end - start).normalized();
        let beside = direction.rot90() * 3.0;
        let start = start + direction * from.radius * camera.scale + beside;
        let end = end - direction * to.radius * camera.scale + beside;
        painter.line_segment([start, end], Stroke::new(line.width, colour));
        draw_arrow_head(painter, end, direction, line.width, colour);
        if line.count > 1 {
            let middle = start + (end - start) / 2.0 + beside * 4.0;
            draw_count(painter, middle, line.count, colour);
        }
    }
}

/// Points along `direction` to `tip`, wider for thicker lines.
fn draw_arrow_head(painter: &Painter, tip: Pos2, direction: Vec2, width: f32, colour: Color32) {
    let back = tip - direction * ARROW_LENGTH;
    let side = direction.rot90() * (ARROW_LENGTH / 2.0 + width);
    painter.add(Shape::convex_polygon(
        vec![tip, back + side, back - side],
        colour,
        Stroke::NONE,
    ));
}

fn draw_count(painter: &Painter, at: Pos2, count: usize, colour: Color32) {
    painter.text(
        at,
        Align2::CENTER_CENTER,
        count.to_string(),
        FontId::proportional(LINE_COUNT_SIZE),
        colour,
    );
}

impl Camera {
    fn to_screen(self, point: Pos2, area: Rect) -> Pos2 {
        area.center() + (point - self.center) * self.scale
    }

    /// The graph point under `pointer` stays where it is.
    fn zoomed(self, factor: f32, pointer: Pos2, area: Rect) -> Camera {
        let under_pointer = self.center + (pointer - area.center()) / self.scale;
        let scale = self.scale * factor;
        Camera {
            center: under_pointer - (pointer - area.center()) / scale,
            scale,
        }
    }

    /// A step of a fifth of the way, evenly in zoom; close enough snaps.
    fn toward(self, target: Camera) -> Camera {
        let scale = self.scale * (target.scale / self.scale).powf(0.2);
        let center = self.center + (target.center - self.center) * 0.2;
        let arrived = (scale / target.scale - 1.0).abs() < 0.01
            && (center - target.center).length() * scale < 1.0;
        match arrived {
            true => target,
            false => Camera { center, scale },
        }
    }
}

fn circle(node: &NodeViewModel) -> Rect {
    Rect::from_center_size(pos2(node.x, node.y), Vec2::splat(2.0 * node.radius))
}

fn colour(node: &NodeViewModel, alpha: f32) -> Color32 {
    let [red, green, blue] = match node.highlight {
        Highlight::None => NORMAL_COLOR,
        Highlight::Changed => CHANGED_COLOR,
        Highlight::Error => ERROR_COLOR,
    };
    Color32::from_rgba_unmultiplied(red, green, blue, (alpha * 255.0) as u8)
}

fn outline(selected: bool, colour: Color32) -> Stroke {
    match selected {
        true => Stroke::new(3.0, SELECTION_COLOR),
        false => Stroke::new(1.5, colour),
    }
}

/// Fades from filled to a faint disc as it opens; its name moves to the top edge.
fn draw_open_node(
    ui: &mut Ui,
    node: &NodeViewModel,
    camera: Camera,
    area: Rect,
    openness: f32,
    selected: bool,
) -> Response {
    let center = camera.to_screen(pos2(node.x, node.y), area);
    let radius = node.radius * camera.scale;
    let fill = colour(node, 1.0 - 0.8 * openness);
    ui.painter_at(area)
        .circle(center, radius, fill, outline(selected, colour(node, 1.0)));
    let name_at = center - Vec2::new(0.0, radius * (0.89 * openness));
    let size = font_size(radius * 0.08, OPEN_NAME_SIZES);
    let name = Rect::from_center_size(name_at, Vec2::new(radius, size + 4.0));
    ui.put(
        name,
        Label::new(RichText::new(&node.name).strong().size(size))
            .sense(Sense::click())
            .selectable(false),
    )
    .on_hover_text(hover_text(node, None))
}

/// `None` when the node is outside the view.
fn draw_node(
    ui: &mut Ui,
    node: &NodeViewModel,
    camera: Camera,
    area: Rect,
    selected: bool,
    incoming: usize,
) -> Option<Response> {
    let center = camera.to_screen(pos2(node.x, node.y), area);
    let radius = node.radius * camera.scale;
    let bounds = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
    if !area.intersects(bounds) {
        return None;
    }
    let circle = draw_circle(ui, node, area, bounds, selected);
    if radius < NAME_MIN_RADIUS {
        return Some(circle.on_hover_text(&node.name));
    }
    let size = font_size(radius * 0.18, NAME_SIZES);
    let name = draw_name(ui, node, bounds, size, incoming);
    if let Some(detail) = node.detail.as_ref().filter(|_| radius > 40.0) {
        draw_detail(ui, detail, bounds, size);
    }
    Some(circle | name)
}

fn draw_circle(
    ui: &mut Ui,
    node: &NodeViewModel,
    area: Rect,
    bounds: Rect,
    selected: bool,
) -> Response {
    ui.painter_at(area).circle(
        bounds.center(),
        bounds.width() / 2.0,
        colour(node, 1.0),
        outline(selected, colour(node, 1.0)),
    );
    ui.interact(
        bounds,
        ui.scope_id().with(("node", node.id)),
        Sense::click(),
    )
}

/// The hover text sits on the name: on the bare circle it would become the circle's accessible name.
fn draw_name(
    ui: &mut Ui,
    node: &NodeViewModel,
    bounds: Rect,
    size: f32,
    incoming: usize,
) -> Response {
    ui.put(
        bounds,
        Label::new(RichText::new(&node.name).size(size))
            .sense(Sense::click())
            .selectable(false),
    )
    .on_hover_text(hover_text(node, Some(incoming)))
}

/// Just below the name.
fn draw_detail(ui: &mut Ui, detail: &str, bounds: Rect, name_size: f32) {
    let detail_size = (name_size * 0.75).max(12.0);
    let below = Rect::from_center_size(
        bounds.center() + Vec2::new(0.0, name_size + 2.0),
        Vec2::new(bounds.width(), detail_size + 2.0),
    );
    ui.put(
        below,
        Label::new(RichText::new(detail).size(detail_size)).selectable(false),
    );
}

fn font_size(wanted: f32, (smallest, largest): (f32, f32)) -> f32 {
    wanted.clamp(smallest, largest)
}

/// Why a node is red, or how busy it is.
fn hover_text(node: &NodeViewModel, incoming: Option<usize>) -> String {
    match (&node.error, incoming) {
        (Some(error), _) => error.clone(),
        (None, Some(incoming)) => format!("{} incoming dependencies", incoming),
        (None, None) => node.detail.clone().unwrap_or_else(|| node.name.clone()),
    }
}

/// A click selects, a click with Ctrl adds to the selection; the right-click menu offers more.
fn node_actions(response: &Response, node: &NodeViewModel) -> Vec<GraphAction> {
    let mut actions = Vec::new();
    if response.clicked() {
        let adding = response.ctx.input(|input| input.modifiers.command);
        actions.push(GraphAction::Select {
            node: node.id,
            adding,
        });
    }
    response.context_menu(|ui| actions.extend(menu(ui, node)));
    actions
}

fn menu(ui: &mut Ui, node: &NodeViewModel) -> Option<GraphAction> {
    let mut chosen = None;
    if !node.children.is_empty() && ui.button("Zoom to").clicked() {
        chosen = Some(GraphAction::ZoomTo(node.id));
    }
    if ui.button("Show only this and changes").clicked() {
        chosen = Some(GraphAction::RestrictTo(node.id));
    }
    if node.detail.is_some() && ui.button("Open in editor").clicked() {
        chosen = Some(GraphAction::OpenEditor(node.id));
    }
    if node.changed && ui.button("Show diff").clicked() {
        chosen = Some(GraphAction::ShowDiff(node.id));
    }
    chosen
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use eframe::egui::Event;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use use_cases::PerNode;

    use super::*;

    /// shop holds Cart.cs; side by side with billing, both too small to open.
    fn shop_and_billing() -> GraphViewModel {
        GraphViewModel {
            nodes: PerNode(vec![
                NodeViewModel {
                    children: vec![NodeId(2)],
                    ..node(0, "shop", 62.5, 50.0)
                },
                NodeViewModel {
                    detail: Some("src/Billing.cs:3".to_string()),
                    ..node(1, "billing", -62.5, 50.0)
                },
                NodeViewModel {
                    detail: Some("shop/Cart.cs:1".to_string()),
                    ..node(2, "Cart.cs", 62.5, 27.0)
                },
            ]),
            top_level: vec![NodeId(0), NodeId(1)],
        }
    }

    fn node(id: usize, name: &str, x: f32, radius: f32) -> NodeViewModel {
        NodeViewModel {
            id: NodeId(id),
            name: name.to_string(),
            x,
            radius,
            ..NodeViewModel::default()
        }
    }

    fn one_line(shown: &[NodeId]) -> Vec<DependencyViewModel> {
        vec![DependencyViewModel {
            from: shown[0],
            to: shown[1],
            count: 4,
            width: 4.0,
        }]
    }

    /// The harness, and the actions of all frames so far.
    fn showing(view_model: GraphViewModel) -> (Harness<'static>, Rc<RefCell<Vec<GraphAction>>>) {
        let mut renderer = GraphRenderer::new(view_model);
        let actions = Rc::new(RefCell::new(Vec::new()));
        let recorded = actions.clone();
        let mut harness = Harness::new_ui(move |ui| {
            recorded
                .borrow_mut()
                .extend(renderer.show(ui, &[], &one_line))
        });
        harness.run();
        (harness, actions)
    }

    #[test]
    fn shows_a_hint_when_there_are_no_nodes() {
        let (harness, _) = showing(GraphViewModel::default());

        assert!(harness.query_by_label("No nodes found").is_some());
    }

    #[test]
    fn a_small_node_shows_its_name_and_location_but_not_its_children() {
        let (harness, _) = showing(shop_and_billing());

        assert!(harness.query_by_label("shop").is_some());
        assert!(harness.query_by_label("src/Billing.cs:3").is_some());
        assert!(harness.query_by_label("Cart.cs").is_none());
    }

    #[test]
    fn zooming_in_on_a_node_reveals_its_children() {
        let (mut harness, _) = showing(shop_and_billing());

        harness.get_by_label("shop").hover();
        harness.input_mut().events.push(Event::Zoom(2.0));
        harness.run();

        assert!(harness.query_by_label("Cart.cs").is_some());
        assert!(
            harness.query_by_label("shop").is_some(),
            "the open node keeps its name"
        );
    }

    #[test]
    fn shows_the_error_of_a_node_as_a_tooltip_on_hover() {
        let mut view_model = shop_and_billing();
        view_model.nodes[NodeId(1)].error = Some("permission denied".to_string());
        let (mut harness, _) = showing(view_model);
        assert!(harness.query_by_label("permission denied").is_none());

        harness.get_by_label("billing").hover();
        harness.run();

        assert!(harness.query_by_label("permission denied").is_some());
    }

    #[test]
    fn a_click_selects_the_node() {
        let (mut harness, actions) = showing(shop_and_billing());

        harness.get_by_label("shop").click();
        harness.run();

        assert!(actions.borrow().contains(&GraphAction::Select {
            node: NodeId(0),
            adding: false
        }));
    }

    #[test]
    fn the_right_click_menu_zooms_to_a_node_and_opens_the_editor() {
        let (mut harness, actions) = showing(shop_and_billing());

        harness.get_by_label("shop").click_secondary();
        harness.run();
        harness.get_by_label("Zoom to").click();
        harness.run();
        harness.get_by_label("billing").click_secondary();
        harness.run();
        harness.get_by_label("Open in editor").click();
        harness.run();

        assert!(actions.borrow().contains(&GraphAction::ZoomTo(NodeId(0))));
        assert!(
            actions
                .borrow()
                .contains(&GraphAction::OpenEditor(NodeId(1)))
        );
    }
}
