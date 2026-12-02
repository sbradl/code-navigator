use std::collections::HashMap;

use eframe::egui::{
    Color32, Direction, FontId, Label, Layout, Mesh, Painter, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, StrokeKind, Tooltip, Ui, UiBuilder, Vec2, Widget, WidgetInfo,
    accesskit::Role, pos2,
};
use use_cases::{DependencyViewModel, GraphViewModel, Highlight, NodeId, NodeViewModel};

const BACKGROUND: Color32 = Color32::from_rgb(11, 22, 38);
const GRID_DOT: Color32 = Color32::from_rgba_unmultiplied_const(120, 170, 220, 28);
const GRID_SPACING: f32 = 26.0;
const NODE_FILL: [u8; 3] = [22, 44, 72];
const OUTLINE_COLOR: Color32 = Color32::from_rgb(90, 180, 230);
const CHANGED_COLOR: Color32 = Color32::from_rgb(245, 150, 30);
const ERROR_COLOR: Color32 = Color32::from_rgb(230, 60, 60);
const SELECTION_COLOR: Color32 = Color32::WHITE;
const NAME_COLOR: Color32 = Color32::from_rgb(200, 228, 248);
/// Lines stay quiet until they touch the selected or hovered node.
const LINE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(90, 180, 230, 35);
const LIT_LINE_COLOR: Color32 = Color32::from_rgba_unmultiplied_const(140, 220, 255, 230);
/// How far a line bends sideways, as a share of its length.
const LINE_BEND: f32 = 0.18;
/// On screen, about how long each straight piece of a curved line is.
const CURVE_PIECE_LENGTH: f32 = 60.0;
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
/// Between the pointer and its tooltip: more than a mouse cursor is tall.
const TOOLTIP_GAP: f32 = 28.0;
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
    ExportGraph,
}

/// Shows the whole graph with seamless zoom: the mouse wheel zooms around the
/// pointer, dragging pans, and a node shows its children once it is large enough.
pub struct GraphRenderer {
    view_model: GraphViewModel,
    camera: Option<Camera>,
    /// Where the view is gliding to. Its camera is worked out anew every frame,
    /// as a new layout may move the nodes.
    target: Option<Target>,
    lines: Lines,
    /// The open nodes around the middle of the view, from the top level down.
    location: Vec<NodeId>,
    view_size: Vec2,
}

/// What the view glides to.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    WholeGraph,
    Node(NodeId),
    /// All changed nodes, the innermost of them.
    Changes,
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
    /// Counted once per new set of lines, not per node and frame.
    busy: HashMap<NodeId, Busy>,
}

impl Lines {
    fn new(shown: &[NodeId], dependencies: Vec<DependencyViewModel>) -> Self {
        let mut busy: HashMap<NodeId, Busy> = HashMap::new();
        for line in &dependencies {
            busy.entry(line.to).or_default().incoming += line.count;
            busy.entry(line.from).or_default().outgoing += line.count;
        }
        Self {
            shown: shown.to_vec(),
            dependencies,
            busy,
        }
    }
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
        self.target = Some(node.map_or(Target::WholeGraph, Target::Node));
    }

    /// Moves the view smoothly so that all changed nodes show, or the whole graph if none changed.
    pub fn zoom_to_changes(&mut self) {
        self.target = Some(Target::Changes);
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
        draw_background(&ui.painter_at(area), area);
        self.move_camera(ui, area, &background);
        let camera = self
            .camera
            .unwrap_or_else(|| self.camera_on(Target::WholeGraph));
        let frame = self.frame(camera, area);
        self.update_lines(&frame.shown, dependencies);
        self.location = self.location_at(&frame, camera, area);
        let focus = self.focus(ui, &frame, camera, area, selected);
        let mut actions = self.draw(ui, &frame, camera, area, selected, &focus);
        actions.extend(background_actions(&background));
        actions
    }

    fn move_camera(&mut self, ui: &Ui, area: Rect, background: &Response) {
        let mut camera = self
            .camera
            .unwrap_or_else(|| self.camera_on(Target::WholeGraph));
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
        if let Some(target) = self.target {
            let goal = self.camera_on(target);
            camera = camera.toward(goal);
            self.target = (camera != goal).then_some(target);
            ui.ctx().request_repaint();
        }
        self.camera = Some(camera);
    }

    /// The camera showing the target, with a small margin.
    fn camera_on(&self, target: Target) -> Camera {
        match target {
            Target::Node(node) => self.fitting(circle(&self.view_model.nodes[node])),
            Target::Changes => self.camera_on_changes(),
            Target::WholeGraph => self.fitting(self.bounds()),
        }
    }

    /// Shows `bounds` whole, with a small margin.
    fn fitting(&self, bounds: Rect) -> Camera {
        let size = self.view_size;
        Camera {
            center: bounds.center(),
            scale: (size.x / bounds.width()).min(size.y / bounds.height()) * 0.95,
        }
    }

    /// Fits the innermost changed nodes. Zoomed out that far, some may still sit
    /// inside closed nodes, whose larger circles then need fitting instead:
    /// repeated until the circles drawn fit; the whole graph when nothing changed.
    fn camera_on_changes(&self) -> Camera {
        let mut camera = self.fitting(self.bounds_of_changes(f32::INFINITY));
        for _ in 0..10 {
            let wider = self.fitting(self.bounds_of_changes(camera.scale));
            if wider.scale >= camera.scale * 0.999 {
                return wider;
            }
            camera = wider;
        }
        camera
    }

    /// Around the changed nodes drawn at `scale`, from the top level down: an open
    /// node is drawn through its changed children, if it has any.
    fn bounds_of_changes(&self, scale: f32) -> Rect {
        let nodes = &self.view_model.nodes;
        let mut bounds = Rect::NOTHING;
        let mut waiting = self.view_model.top_level.clone();
        while let Some(node) = waiting.pop() {
            let node = &nodes[node];
            let changed_children: Vec<NodeId> = node
                .children
                .iter()
                .copied()
                .filter(|child| nodes[*child].changed)
                .collect();
            if !node.changed {
                continue;
            }
            match node.radius * scale >= OPEN_START && !changed_children.is_empty() {
                true => waiting.extend(changed_children),
                false => bounds = bounds.union(circle(node)),
            }
        }
        match bounds.is_positive() {
            true => bounds,
            false => self.bounds(),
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
            self.lines = Lines::new(shown, dependencies(shown));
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
        focus: &[NodeId],
    ) -> Vec<GraphAction> {
        let mut actions = self.draw_open_nodes(ui, frame, camera, area, selected);
        let counts = self.draw_lines(&ui.painter_at(area), camera, area, focus);
        actions.extend(self.draw_shown_nodes(ui, frame, camera, area, selected));
        let painter = ui.painter_at(area);
        for (at, count) in counts {
            draw_count(&painter, at, count);
        }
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

    /// The selected nodes and the one under the pointer.
    fn focus(
        &self,
        ui: &Ui,
        frame: &Frame,
        camera: Camera,
        area: Rect,
        selected: &[NodeId],
    ) -> Vec<NodeId> {
        let mut focus = selected.to_vec();
        focus.extend(self.hovered(ui, frame, camera, area));
        focus
    }

    /// The smallest shown node under the pointer.
    /// Over the graph only: a node reaching under the top bar or the diff panel is not hovered there.
    fn hovered(&self, ui: &Ui, frame: &Frame, camera: Camera, area: Rect) -> Option<NodeId> {
        if !ui.rect_contains_pointer(area) {
            return None;
        }
        let pointer = ui.input(|input| input.pointer.hover_pos())?;
        let radius = |node: &&NodeId| self.view_model.nodes[**node].radius;
        frame
            .shown
            .iter()
            .filter(|node| {
                let view_model = &self.view_model.nodes[**node];
                let center = camera.to_screen(pos2(view_model.x, view_model.y), area);
                center.distance(pointer) <= view_model.radius * camera.scale
            })
            .min_by(|a, b| radius(a).total_cmp(&radius(b)))
            .copied()
    }

    /// Lines that touch the focus, or a node inside it, light up.
    /// Returns where the counts of the lit lines go, to be drawn above the nodes.
    fn draw_lines(
        &self,
        painter: &Painter,
        camera: Camera,
        area: Rect,
        focus: &[NodeId],
    ) -> Vec<(Pos2, usize)> {
        let focus = self.beneath(focus);
        let mut counts = Vec::new();
        let mut faint = Mesh::default();
        for line in &self.lines.dependencies {
            let lit = focus.contains(&line.from) || focus.contains(&line.to);
            let curve = self.curve(line, camera, area);
            if !Rect::from_points(&curve).intersects(area) {
                continue;
            }
            let width = (line.width * 0.5).max(1.0);
            match lit {
                true => draw_lit_line(painter, curve, width),
                false => add_faint_line(&mut faint, curve, width),
            }
            if lit && line.count > 1 {
                counts.push((point_on(curve, 0.5), line.count));
            }
        }
        // one mesh for the many faint lines: far cheaper than a shape for each
        painter.add(faint);
        counts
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
                self.busy(*node),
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

    /// The node's dependencies among the lines shown.
    fn busy(&self, node: NodeId) -> Busy {
        self.lines.busy.get(&node).copied().unwrap_or_default()
    }

    /// On screen, from circle edge to circle edge, bent to one side, so lines both
    /// ways between two nodes stay apart: start, bend and end of a quadratic curve.
    fn curve(&self, line: &DependencyViewModel, camera: Camera, area: Rect) -> [Pos2; 3] {
        let from = &self.view_model.nodes[line.from];
        let to = &self.view_model.nodes[line.to];
        let start = camera.to_screen(pos2(from.x, from.y), area);
        let end = camera.to_screen(pos2(to.x, to.y), area);
        let bend = start + (end - start) / 2.0 + (end - start).rot90() * LINE_BEND;
        let start = start + (bend - start).normalized() * from.radius * camera.scale;
        let end = end + (bend - end).normalized() * to.radius * camera.scale;
        [start, bend, end]
    }
}

/// At most `most` straight pieces, more for longer curves: much cheaper to draw than an exact curve.
fn flattened(curve: [Pos2; 3], most: f32) -> impl Iterator<Item = Pos2> + Clone {
    let length = curve[0].distance(curve[1]) + curve[1].distance(curve[2]);
    let pieces = (length / CURVE_PIECE_LENGTH).clamp(2.0, most) as usize;
    (0..=pieces).map(move |piece| point_on(curve, piece as f32 / pieces as f32))
}

/// The point at `t`, 0 at the start to 1 at the end, of a quadratic curve.
fn point_on([start, bend, end]: [Pos2; 3], t: f32) -> Pos2 {
    let rest = 1.0 - t;
    let vector =
        start.to_vec2() * rest * rest + bend.to_vec2() * 2.0 * rest * t + end.to_vec2() * t * t;
    vector.to_pos2()
}

/// Smooth edges, with an arrow at the node depended on.
fn draw_lit_line(painter: &Painter, curve: [Pos2; 3], width: f32) {
    painter.add(Shape::line(
        flattened(curve, 8.0).collect(),
        Stroke::new(width, LIT_LINE_COLOR),
    ));
    let arrow = arrow_head(curve, width).to_vec();
    painter.add(Shape::convex_polygon(arrow, LIT_LINE_COLOR, Stroke::NONE));
}

/// Without smoothed edges, which a faint line does not need.
fn add_faint_line(mesh: &mut Mesh, curve: [Pos2; 3], width: f32) {
    // a faint line hides its corners well, and there are thousands of them
    let points = flattened(curve, 4.0);
    for (from, to) in points.clone().zip(points.skip(1)) {
        let side = (to - from).normalized().rot90() * width / 2.0;
        let corners = [from + side, from - side, to - side, to + side];
        add_polygon(mesh, &corners);
    }
    add_polygon(mesh, &arrow_head(curve, width));
}

/// A convex polygon, as a fan of triangles.
fn add_polygon(mesh: &mut Mesh, corners: &[Pos2]) {
    let first = mesh.vertices.len() as u32;
    for corner in corners {
        mesh.colored_vertex(*corner, LINE_COLOR);
    }
    for next in 1..corners.len() as u32 - 1 {
        mesh.add_triangle(first, first + next, first + next + 1);
    }
}

/// Points along the curve's end to its tip, wider for thicker lines.
fn arrow_head([_, bend, tip]: [Pos2; 3], width: f32) -> [Pos2; 3] {
    let direction = (tip - bend).normalized();
    let back = tip - direction * ARROW_LENGTH;
    let side = direction.rot90() * (ARROW_LENGTH / 2.0 + width);
    [tip, back + side, back - side]
}

/// White on a dark pill, so it reads above lines and nodes.
fn draw_count(painter: &Painter, at: Pos2, count: usize) {
    let text = painter.layout_no_wrap(
        count.to_string(),
        FontId::proportional(LINE_COUNT_SIZE),
        Color32::WHITE,
    );
    let pill = Rect::from_center_size(at, text.size() + Vec2::new(10.0, 4.0));
    painter.rect(
        pill,
        pill.height() / 2.0,
        BACKGROUND,
        Stroke::new(1.0, LIT_LINE_COLOR),
        StrokeKind::Outside,
    );
    painter.galley(pill.center() - text.size() / 2.0, text, Color32::WHITE);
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

fn fill(alpha: f32) -> Color32 {
    let [red, green, blue] = NODE_FILL;
    Color32::from_rgba_unmultiplied(red, green, blue, (alpha * 200.0) as u8)
}

/// The ring tells a selected, broken or changed node apart.
fn outline(node: &NodeViewModel, selected: bool) -> Stroke {
    match (selected, node.highlight) {
        (true, _) => Stroke::new(3.0, SELECTION_COLOR),
        (false, Highlight::Error) => Stroke::new(3.0, ERROR_COLOR),
        (false, Highlight::Changed) => Stroke::new(3.0, CHANGED_COLOR),
        (false, Highlight::None) => Stroke::new(1.2, OUTLINE_COLOR),
    }
}

fn draw_background(painter: &Painter, area: Rect) {
    painter.rect_filled(area, 0.0, BACKGROUND);
    let mut dots = Mesh::default();
    let mut y = area.top();
    while y < area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            dots.add_colored_rect(
                Rect::from_center_size(pos2(x, y), Vec2::splat(2.0)),
                GRID_DOT,
            );
            x += GRID_SPACING;
        }
        y += GRID_SPACING;
    }
    painter.add(dots);
}

/// How many dependencies point to a node and from it.
#[derive(Clone, Copy, Default)]
struct Busy {
    incoming: usize,
    outgoing: usize,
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
    ui.painter_at(area).circle(
        center,
        radius,
        fill(1.0 - 0.8 * openness),
        outline(node, selected),
    );
    let name_at = center - Vec2::new(0.0, radius * (0.89 * openness));
    let size = font_size(radius * 0.08, OPEN_NAME_SIZES);
    let name = Rect::from_center_size(name_at, Vec2::new(radius, size + 4.0));
    let name = put(
        ui,
        name,
        Label::new(
            RichText::new(&node.name)
                .strong()
                .size(size)
                .color(NAME_COLOR),
        )
        .sense(Sense::click())
        .selectable(false),
    );
    with_tooltip(name, || hover_text(node, None))
}

/// `None` when the node is outside the view.
fn draw_node(
    ui: &mut Ui,
    node: &NodeViewModel,
    camera: Camera,
    area: Rect,
    selected: bool,
    busy: Busy,
) -> Option<Response> {
    let center = camera.to_screen(pos2(node.x, node.y), area);
    let radius = node.radius * camera.scale;
    let bounds = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
    if !area.intersects(bounds) {
        return None;
    }
    let circle = draw_circle(ui, node, area, bounds, selected);
    if radius < NAME_MIN_RADIUS {
        return Some(with_tooltip(circle, || node.name.clone()));
    }
    let size = font_size(radius * 0.18, NAME_SIZES);
    let name = draw_name(ui, node, bounds, size, busy);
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
        fill(1.0),
        outline(node, selected),
    );
    ui.interact(
        bounds,
        ui.scope_id().with(("node", node.id)),
        Sense::click(),
    )
}

/// The hover text sits on the name: on the bare circle it would become the circle's accessible name.
fn draw_name(ui: &mut Ui, node: &NodeViewModel, bounds: Rect, size: f32, busy: Busy) -> Response {
    let name = put(
        ui,
        bounds,
        Label::new(RichText::new(&node.name).size(size).color(NAME_COLOR))
            .sense(Sense::click())
            .selectable(false),
    );
    with_tooltip(name, || hover_text(node, Some(busy)))
}

/// Beside the pointer, below and right of it, clear of the mouse cursor;
/// the text is only made while it shows.
fn with_tooltip(response: Response, text: impl FnOnce() -> String) -> Response {
    Tooltip::for_enabled(&response)
        .at_pointer()
        .gap(TOOLTIP_GAP)
        .show(|ui| ui.label(text()));
    response
}

/// Just below the name.
fn draw_detail(ui: &mut Ui, detail: &str, bounds: Rect, name_size: f32) {
    let detail_size = (name_size * 0.75).max(12.0);
    let below = Rect::from_center_size(
        bounds.center() + Vec2::new(0.0, name_size + 2.0),
        Vec2::new(bounds.width(), detail_size + 2.0),
    );
    put(
        ui,
        below,
        Label::new(RichText::new(detail).size(detail_size).color(NAME_COLOR)).selectable(false),
    );
}

/// Like `ui.put`, but centred without stretching the words of a wrapped name across the line.
fn put(ui: &mut Ui, rect: Rect, widget: impl Widget) -> Response {
    let layout = Layout::centered_and_justified(Direction::TopDown).with_cross_justify(false);
    ui.scope_builder(UiBuilder::new().max_rect(rect).layout(layout), |ui| {
        ui.add(widget)
    })
    .inner
}

fn font_size(wanted: f32, (smallest, largest): (f32, f32)) -> f32 {
    wanted.clamp(smallest, largest)
}

/// Why a node is red, or how busy it is.
fn hover_text(node: &NodeViewModel, busy: Option<Busy>) -> String {
    match (&node.error, busy) {
        (Some(error), _) => error.clone(),
        (None, Some(busy)) => format!(
            "Dependencies:\n{} incoming\n{} outgoing",
            busy.incoming, busy.outgoing
        ),
        (None, None) => node.detail.clone().unwrap_or_else(|| node.name.clone()),
    }
}

/// A click clears the selection; the right-click menu exports the graph.
fn background_actions(background: &Response) -> Vec<GraphAction> {
    let mut actions = Vec::new();
    if background.clicked() {
        actions.push(GraphAction::ClearSelection);
    }
    background.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Graph"));
    background.context_menu(|ui| {
        if ui.button("Export graph...").clicked() {
            actions.push(GraphAction::ExportGraph);
        }
    });
    actions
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

    /// Two changed files far apart, each holding one changed class.
    fn two_changed_files() -> GraphViewModel {
        let changed =
            |id: usize, name: &str, x: f32, radius: f32, children: Vec<NodeId>| NodeViewModel {
                changed: true,
                children,
                ..node(id, name, x, radius)
            };
        GraphViewModel {
            nodes: PerNode(vec![
                changed(0, "left.ts", -10.0, 3.0, vec![NodeId(1)]),
                changed(1, "Left", -10.0, 1.5, vec![]),
                changed(2, "right.ts", 10.0, 3.0, vec![NodeId(3)]),
                changed(3, "Right", 10.0, 1.5, vec![]),
            ]),
            top_level: vec![NodeId(0), NodeId(2)],
        }
    }

    #[test]
    fn zooming_to_changes_fits_the_closed_files_when_their_classes_would_not_show() {
        let mut renderer = GraphRenderer::new(two_changed_files());
        renderer.view_size = Vec2::new(600.0, 600.0);

        let camera = renderer.camera_on(Target::Changes);

        // fitting the classes alone leaves the files closed, so the files must fit: 2 · (10 + 3) wide
        assert!((camera.scale - 600.0 * 0.95 / 26.0).abs() < 0.01);
        assert_eq!(camera.center, pos2(0.0, 0.0));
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
