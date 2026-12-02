use std::rc::Rc;
use std::time::{Duration, Instant};

use eframe::egui::Ui;
use use_cases::{Diff, Graph, NodeId, RingLayout, ShowGraphUseCase};

use crate::graph_renderer::{GraphAction, GraphRenderer};

/// What of the graph is shown: the selected nodes, the restriction and where the view is.
pub struct GraphView {
    selected: Vec<NodeId>,
    /// The nodes shown besides the changed ones; `None` shows all.
    restriction: Option<Vec<NodeId>>,
    /// Shows only the changed nodes, and zooms to them whenever the changes change.
    following_changes: bool,
    renderer: Option<GraphRenderer>,
    /// The graph, diff or restriction changed since the renderer last got a view model.
    outdated: bool,
    layout_took: Duration,
    show_graph: ShowGraphUseCase,
}

impl Default for GraphView {
    fn default() -> Self {
        Self {
            selected: Vec::new(),
            restriction: None,
            following_changes: true,
            renderer: None,
            outdated: true,
            layout_took: Duration::ZERO,
            show_graph: ShowGraphUseCase::new(Rc::new(RingLayout)),
        }
    }
}

impl GraphView {
    pub fn show(&mut self, ui: &mut Ui, graph: &Graph, diff: Option<&Diff>) -> Vec<GraphAction> {
        if std::mem::take(&mut self.outdated) {
            self.lay_out(graph, diff);
        }
        let show_graph = &self.show_graph;
        let dependencies = |shown: &[NodeId]| show_graph.dependencies(graph, shown);
        match &mut self.renderer {
            Some(renderer) => renderer.show(ui, &self.selected, &dependencies),
            None => Vec::new(),
        }
    }

    fn lay_out(&mut self, graph: &Graph, diff: Option<&Diff>) {
        let nothing_changed = Diff::default();
        let diff = diff.unwrap_or(&nothing_changed);
        let started = Instant::now();
        // with nothing changed, following shows the whole graph rather than none of it
        let anything_changed = || graph.changed(diff).iter().any(|changed| *changed);
        let restriction = match self.following_changes && anything_changed() {
            true => Some(&[][..]),
            false => self.restriction.as_deref(),
        };
        let view_model = self.show_graph.handle(graph, diff, restriction);
        self.layout_took = started.elapsed();
        let renderer = match &mut self.renderer {
            Some(renderer) => {
                renderer.replace(view_model);
                renderer
            }
            None => self.renderer.insert(GraphRenderer::new(view_model)),
        };
        // a new layout follows a change of the graph, the diff or the mode
        if self.following_changes {
            renderer.zoom_to_changes();
        }
    }

    /// The graph, diff or restriction changed.
    pub fn outdate(&mut self) {
        self.outdated = true;
    }

    /// Selection and restriction stay on the nodes of the same names.
    pub fn renumber(&mut self, same: impl Fn(&[NodeId]) -> Vec<NodeId>) {
        self.selected = same(&self.selected);
        self.restriction = self.restriction.as_deref().map(same);
    }

    pub fn layout_timing(&self) -> String {
        format!(
            "Laying out the graph: {:.1} s",
            self.layout_took.as_secs_f32()
        )
    }

    /// Where the middle of the view is.
    pub fn zoom_path(&self, graph: Option<&Graph>) -> Vec<(NodeId, String)> {
        match (graph, &self.renderer) {
            (Some(graph), Some(renderer)) => renderer
                .location()
                .iter()
                .map(|node| (*node, graph.nodes[*node].name.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn zoom_to(&mut self, node: Option<NodeId>) {
        if let Some(renderer) = &mut self.renderer {
            renderer.zoom_to(node);
        }
    }

    pub fn selected(&self) -> &[NodeId] {
        &self.selected
    }

    pub fn select(&mut self, node: NodeId, adding: bool) {
        match adding {
            true => toggle(&mut self.selected, node),
            false => self.selected = vec![node],
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    pub fn restricted(&self) -> bool {
        self.restriction.is_some()
    }

    pub fn following_changes(&self) -> bool {
        self.following_changes
    }

    /// Showing only the changed nodes ends a restriction; stopping shows all nodes again.
    pub fn follow_changes(&mut self, following: bool) {
        self.following_changes = following;
        self.restriction = None;
        self.outdated = true;
    }

    /// Shows only the node, and the selected nodes when it is one of them, besides the changed ones.
    pub fn restrict_to(&mut self, node: NodeId) {
        let nodes = match self.selected.contains(&node) {
            true => self.selected.clone(),
            false => vec![node],
        };
        self.restrict(Some(nodes));
        self.zoom_to(Some(node));
    }

    /// Ends following the changes.
    pub fn restrict(&mut self, nodes: Option<Vec<NodeId>>) {
        self.restriction = nodes;
        self.following_changes = false;
        self.outdated = true;
    }
}

fn toggle(selected: &mut Vec<NodeId>, node: NodeId) {
    match selected.iter().position(|known| *known == node) {
        Some(index) => {
            selected.remove(index);
        }
        None => selected.push(node),
    }
}
