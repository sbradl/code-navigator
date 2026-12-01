use std::rc::Rc;

use crate::{DependencyViewModel, Diff, Graph, GraphLayout, GraphViewModel, Node, NodeViewModel};

const NODE_RADIUS: f32 = 50.0;
const NORMAL_COLOR: [u8; 3] = [40, 90, 60];
const CHANGED_COLOR: [u8; 3] = [200, 120, 20];
const ERROR_COLOR: [u8; 3] = [200, 40, 40];

/// The children of the zoomed node, or the top-level nodes, with the
/// dependencies between them; changed nodes highlighted, and nodes with many
/// incoming dependencies drawn larger.
pub struct ShowGraphUseCase {
    layout: Rc<dyn GraphLayout>,
}

impl ShowGraphUseCase {
    pub fn new(layout: Rc<dyn GraphLayout>) -> Self {
        Self { layout }
    }

    pub fn handle(&self, graph: &Graph, zoom: Option<usize>, diff: &Diff) -> GraphViewModel {
        let shown = graph.children_of(zoom);
        let dependencies = graph.dependencies_between(&shown);
        let changed = graph.changed(diff);
        let mut nodes: Vec<NodeViewModel> = shown
            .iter()
            .map(|id| node_view_model(&graph.nodes[*id], changed[*id]))
            .collect();
        for (_, to, count) in &dependencies {
            nodes[*to].incoming += count;
        }
        self.place(&mut nodes);
        GraphViewModel {
            nodes,
            dependencies: dependencies
                .into_iter()
                .map(dependency_view_model)
                .collect(),
        }
    }

    fn place(&self, nodes: &mut [NodeViewModel]) {
        for node in nodes.iter_mut() {
            node.radius = radius_for(node.incoming);
        }
        let radii: Vec<f32> = nodes.iter().map(|node| node.radius).collect();
        for (node, (x, y)) in nodes.iter_mut().zip(self.layout.place(&radii)) {
            (node.x, node.y) = (x, y);
        }
    }
}

fn node_view_model(node: &Node, changed: bool) -> NodeViewModel {
    NodeViewModel {
        id: node.id,
        name: node.name.clone(),
        detail: node
            .location
            .as_ref()
            .map(|location| format!("{}:{}", location.file, location.line)),
        color: color_of(node, changed),
        error: node.error.clone(),
        has_children: !node.children.is_empty(),
        changed,
        ..NodeViewModel::default()
    }
}

fn color_of(node: &Node, changed: bool) -> [u8; 3] {
    match (&node.error, changed) {
        (Some(_), _) => ERROR_COLOR,
        (None, true) => CHANGED_COLOR,
        (None, false) => NORMAL_COLOR,
    }
}

/// Grows slowly, so a busy node stands out without crowding the others.
fn radius_for(incoming: usize) -> f32 {
    NODE_RADIUS * (1.0 + 0.2 * (incoming as f32).ln_1p())
}

/// Many dependencies between two nodes make one thick line.
fn dependency_view_model((from, to, count): (usize, usize, usize)) -> DependencyViewModel {
    DependencyViewModel {
        from,
        to,
        count,
        width: 1.5 + 2.0 * (count as f32).ln(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dependency, RingLayout, SourceLocation};

    fn graph() -> Graph {
        let node = |id: usize, name: &str| Node {
            id,
            name: name.to_string(),
            ..Node::default()
        };
        let mut graph = Graph {
            nodes: vec![node(0, "shop"), node(1, "billing"), node(2, "Cart.cs")],
        };
        graph.nodes[0].dependencies.push(Dependency {
            target: 1,
            count: 3,
        });
        graph.nodes[0].children.push(2);
        graph.nodes[2].parent = Some(0);
        graph.nodes[2].location = Some(SourceLocation {
            file: "shop/Cart.cs".to_string(),
            line: 1,
            last_line: 9,
        });
        graph
    }

    fn shown(zoom: Option<usize>, diff: &Diff) -> GraphViewModel {
        ShowGraphUseCase::new(Rc::new(RingLayout)).handle(&graph(), zoom, diff)
    }

    #[test]
    fn shows_the_top_level_nodes_and_a_thick_line_for_many_dependencies() {
        let view_model = shown(None, &Diff::default());

        assert_eq!(
            view_model
                .nodes
                .iter()
                .map(|node| node.name.as_str())
                .collect::<Vec<_>>(),
            vec!["shop", "billing"]
        );
        assert_eq!(view_model.dependencies[0].count, 3);
        assert!(view_model.dependencies[0].width > 3.0);
        assert!(view_model.nodes[0].has_children);
    }

    #[test]
    fn a_node_with_incoming_dependencies_is_larger() {
        let nodes = shown(None, &Diff::default()).nodes;

        assert_eq!(nodes[1].incoming, 3);
        assert!(nodes[1].radius > nodes[0].radius);
    }

    #[test]
    fn zooming_in_shows_the_children_with_their_source_location() {
        let nodes = shown(Some(0), &Diff::default()).nodes;

        assert_eq!(nodes[0].name, "Cart.cs");
        assert_eq!(nodes[0].detail.as_deref(), Some("shop/Cart.cs:1"));
    }

    #[test]
    fn a_changed_node_and_the_nodes_above_it_are_highlighted() {
        let diff = Diff::parse(
            "diff --git a/shop/Cart.cs b/shop/Cart.cs\n+++ b/shop/Cart.cs\n@@ -2 +2 @@\n-a\n+b\n",
        );

        let nodes = shown(None, &diff).nodes;

        assert!(nodes[0].changed);
        assert_eq!(nodes[0].color, CHANGED_COLOR);
        assert!(!nodes[1].changed);
    }
}
