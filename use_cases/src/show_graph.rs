use std::collections::HashMap;
use std::rc::Rc;

use crate::connected_order::connected_order;
use crate::{
    DependencyCount, DependencyViewModel, Diff, Graph, GraphLayout, GraphViewModel, Highlight,
    Node, NodeId, NodeViewModel, PerNode,
};

const NODE_RADIUS: f32 = 50.0;

/// The whole graph laid out, children inside their parent and nodes that depend
/// on each other side by side; changed nodes highlighted; top-level nodes with
/// many incoming dependencies larger. Restricted to some nodes, only those, the
/// nodes above them and the changed nodes show.
pub struct ShowGraphUseCase {
    layout: Rc<dyn GraphLayout>,
}

impl ShowGraphUseCase {
    pub fn new(layout: Rc<dyn GraphLayout>) -> Self {
        Self { layout }
    }

    /// `restriction`: the nodes to show besides the changed ones; `None` shows all.
    pub fn handle(
        &self,
        graph: &Graph,
        diff: &Diff,
        restriction: Option<&[NodeId]>,
    ) -> GraphViewModel {
        let changed = graph.changed(diff);
        let shown = shown_nodes(graph, &changed, restriction);
        let mut nodes: PerNode<NodeViewModel> = graph
            .nodes
            .iter()
            .map(|node| node_view_model(node, changed[node.id], &shown))
            .collect();
        let top_level = self.place_top_level(graph, &shown, &mut nodes);
        GraphViewModel { nodes, top_level }
    }

    /// The lines between the shown nodes, counting every dependency beneath them.
    pub fn dependencies(&self, graph: &Graph, shown: &[NodeId]) -> Vec<DependencyViewModel> {
        graph
            .dependencies_between(shown)
            .into_iter()
            .map(|between| DependencyCount {
                from: shown[between.from],
                to: shown[between.to],
                count: between.count,
            })
            .map(dependency_view_model)
            .collect()
    }

    /// Places the shown top-level nodes, and their children inside them, in connected order.
    fn place_top_level(
        &self,
        graph: &Graph,
        shown: &PerNode<bool>,
        nodes: &mut PerNode<NodeViewModel>,
    ) -> Vec<NodeId> {
        let siblings = graph.dependencies_between_siblings();
        let top_level: Vec<NodeId> = graph
            .children_of(None)
            .into_iter()
            .filter(|node| shown[*node])
            .collect();
        let top_level = connected_order(&top_level, ties(&siblings, None));
        let radii = top_level_radii(&top_level, ties(&siblings, None));
        for ((node, radius), (x, y)) in top_level.iter().zip(&radii).zip(self.layout.place(&radii))
        {
            (nodes[*node].x, nodes[*node].y, nodes[*node].radius) = (x, y, *radius);
            self.place_children(nodes, *node, &siblings);
        }
        top_level
    }

    fn place_children(
        &self,
        nodes: &mut PerNode<NodeViewModel>,
        parent: NodeId,
        siblings: &Siblings,
    ) {
        let (x, y, radius) = (nodes[parent].x, nodes[parent].y, nodes[parent].radius);
        let children = connected_order(&nodes[parent].children, ties(siblings, Some(parent)));
        nodes[parent].children = children.clone();
        let (child_radius, offsets) = self.layout.place_inside(children.len(), radius);
        for (child, (dx, dy)) in children.into_iter().zip(offsets) {
            (nodes[child].x, nodes[child].y, nodes[child].radius) = (x + dx, y + dy, child_radius);
            self.place_children(nodes, child, siblings);
        }
    }
}

/// Per parent, `None` for the top level, the dependencies between its children.
type Siblings = HashMap<Option<NodeId>, Vec<DependencyCount>>;

fn ties(siblings: &Siblings, parent: Option<NodeId>) -> &[DependencyCount] {
    siblings.get(&parent).map_or(&[], Vec::as_slice)
}

/// Per node id; a restriction keeps its nodes, everything beneath and above them, and the changed nodes.
fn shown_nodes(
    graph: &Graph,
    changed: &PerNode<bool>,
    restriction: Option<&[NodeId]>,
) -> PerNode<bool> {
    let Some(restriction) = restriction else {
        return PerNode(vec![true; graph.nodes.len()]);
    };
    let mut shown = changed.clone();
    for node in restriction {
        graph
            .path_to(*node)
            .into_iter()
            .for_each(|above| shown[above] = true);
        show_beneath(graph, *node, &mut shown);
    }
    shown
}

fn show_beneath(graph: &Graph, node: NodeId, shown: &mut PerNode<bool>) {
    shown[node] = true;
    for child in &graph.nodes[node].children {
        show_beneath(graph, *child, shown);
    }
}

fn top_level_radii(top_level: &[NodeId], ties: &[DependencyCount]) -> Vec<f32> {
    top_level
        .iter()
        .map(|node| {
            ties.iter()
                .filter(|tie| tie.to == *node)
                .map(|tie| tie.count)
                .sum()
        })
        .map(radius_for)
        .collect()
}

fn node_view_model(node: &Node, changed: bool, shown: &PerNode<bool>) -> NodeViewModel {
    NodeViewModel {
        id: node.id,
        name: node.name.clone(),
        detail: node
            .location
            .as_ref()
            .map(|location| format!("{}:{}", location.file, location.line)),
        highlight: highlight_of(node, changed),
        error: node.error.clone(),
        children: node
            .children
            .iter()
            .copied()
            .filter(|child| shown[*child])
            .collect(),
        changed,
        ..NodeViewModel::default()
    }
}

fn highlight_of(node: &Node, changed: bool) -> Highlight {
    match (&node.error, changed) {
        (Some(_), _) => Highlight::Error,
        (None, true) => Highlight::Changed,
        (None, false) => Highlight::None,
    }
}

/// Grows slowly, so a busy node stands out without crowding the others.
fn radius_for(incoming: usize) -> f32 {
    NODE_RADIUS * (1.0 + 0.2 * (incoming as f32).ln_1p())
}

/// Many dependencies between two nodes make one thick line.
fn dependency_view_model(dependency: DependencyCount) -> DependencyViewModel {
    DependencyViewModel {
        from: dependency.from,
        to: dependency.to,
        count: dependency.count,
        width: 1.5 + 2.0 * (dependency.count as f32).ln(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dependency, RingLayout, SourceLocation};

    fn graph() -> Graph {
        let node = |id: usize, name: &str| Node {
            id: NodeId(id),
            name: name.to_string(),
            ..Node::default()
        };
        let mut graph = Graph {
            nodes: PerNode(vec![
                node(0, "shop"),
                node(1, "billing"),
                node(2, "Cart.cs"),
            ]),
        };
        graph.nodes[NodeId(2)].dependencies.push(Dependency {
            target: NodeId(1),
            count: 3,
            ..Dependency::default()
        });
        graph.nodes[NodeId(0)].children.push(NodeId(2));
        graph.nodes[NodeId(2)].parent = Some(NodeId(0));
        graph.nodes[NodeId(2)].location = Some(SourceLocation {
            file: "shop/Cart.cs".to_string(),
            line: 1,
            last_line: 9,
        });
        graph
    }

    fn use_case() -> ShowGraphUseCase {
        ShowGraphUseCase::new(Rc::new(RingLayout))
    }

    #[test]
    fn a_restriction_shows_its_node_with_everything_beneath_and_the_changed_nodes() {
        let mut graph = graph();
        graph.nodes.push(Node {
            id: NodeId(3),
            name: "tools".to_string(),
            folder: Some("tools".to_string()),
            ..Node::default()
        });
        let diff = Diff::parse(
            "diff --git a/tools/a.cs b/tools/a.cs\n+++ b/tools/a.cs\n@@ -2 +2 @@\n-a\n+b\n",
        );

        let view_model = use_case().handle(&graph, &diff, Some(&[NodeId(0)]));

        assert_eq!(view_model.top_level, vec![NodeId(0), NodeId(3)]);
        assert_eq!(view_model.nodes[NodeId(0)].children, vec![NodeId(2)]);
    }

    #[test]
    fn children_sit_inside_their_parent_with_their_source_location() {
        let view_model = use_case().handle(&graph(), &Diff::default(), None);
        let (shop, cart) = (&view_model.nodes[NodeId(0)], &view_model.nodes[NodeId(2)]);

        assert_eq!(view_model.top_level, vec![NodeId(0), NodeId(1)]);
        assert!((cart.x - shop.x).hypot(cart.y - shop.y) + cart.radius <= shop.radius);
        assert_eq!(cart.detail.as_deref(), Some("shop/Cart.cs:1"));
    }

    #[test]
    fn a_top_level_node_with_incoming_dependencies_is_larger() {
        let nodes = use_case().handle(&graph(), &Diff::default(), None).nodes;

        assert!(nodes[NodeId(1)].radius > nodes[NodeId(0)].radius);
    }

    #[test]
    fn lines_join_the_shown_nodes_by_id_and_grow_thick_with_their_count() {
        let shown_open = use_case().dependencies(&graph(), &[NodeId(2), NodeId(1)]);
        let shown_closed = use_case().dependencies(&graph(), &[NodeId(0), NodeId(1)]);

        assert_eq!(shown_open[0].from, NodeId(2));
        assert_eq!(
            (
                shown_closed[0].from,
                shown_closed[0].to,
                shown_closed[0].count
            ),
            (NodeId(0), NodeId(1), 3)
        );
        assert!(shown_closed[0].width > 3.0);
    }

    #[test]
    fn a_changed_node_and_the_nodes_above_it_are_highlighted() {
        let diff = Diff::parse(
            "diff --git a/shop/Cart.cs b/shop/Cart.cs\n+++ b/shop/Cart.cs\n@@ -2 +2 @@\n-a\n+b\n",
        );

        let nodes = use_case().handle(&graph(), &diff, None).nodes;

        assert!(nodes[NodeId(0)].changed && nodes[NodeId(2)].changed);
        assert_eq!(nodes[NodeId(0)].highlight, Highlight::Changed);
        assert!(!nodes[NodeId(1)].changed);
    }

    #[test]
    fn an_error_outweighs_a_change_in_the_highlight() {
        let mut graph = graph();
        graph.nodes[NodeId(2)].error = Some("could not parse".to_string());
        let diff = Diff::parse(
            "diff --git a/shop/Cart.cs b/shop/Cart.cs\n+++ b/shop/Cart.cs\n@@ -2 +2 @@\n-a\n+b\n",
        );

        let nodes = use_case().handle(&graph, &diff, None).nodes;

        assert_eq!(nodes[NodeId(2)].highlight, Highlight::Error);
    }
}
