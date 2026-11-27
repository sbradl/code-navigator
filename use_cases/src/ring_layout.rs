use crate::{Graph, GraphLayout, GraphViewModel, Node, NodeViewModel};

const NODE_RADIUS: f32 = 50.0;
const GAP_BETWEEN_NEIGHBORS: f32 = 25.0;
const NORMAL_COLOR: [u8; 3] = [40, 90, 60];
const ERROR_COLOR: [u8; 3] = [200, 40, 40];

pub struct RingLayout;

impl GraphLayout for RingLayout {
    fn layout(&self, graph: &Graph) -> GraphViewModel {
        let count = graph.nodes.len();
        GraphViewModel {
            nodes: graph
                .nodes
                .iter()
                .enumerate()
                .map(|(index, node)| placed(node, position(index, count)))
                .collect(),
        }
    }
}

/// A single node sits at the center; more nodes share a ring, clockwise from the right.
fn position(index: usize, count: usize) -> (f32, f32) {
    if count == 1 {
        return (0.0, 0.0);
    }
    let angle = std::f32::consts::TAU * index as f32 / count as f32;
    let radius = ring_radius(count);
    (radius * angle.cos(), radius * angle.sin())
}

/// Neighbors sit one chord apart: two node radii plus the gap.
fn ring_radius(node_count: usize) -> f32 {
    let chord = 2.0 * NODE_RADIUS + GAP_BETWEEN_NEIGHBORS;
    chord / (2.0 * (std::f32::consts::PI / node_count as f32).sin())
}

fn placed(node: &Node, (x, y): (f32, f32)) -> NodeViewModel {
    NodeViewModel {
        name: node.name.clone(),
        x,
        y,
        radius: NODE_RADIUS,
        color: color_of(node),
        error: node.error.clone(),
    }
}

fn color_of(node: &Node) -> [u8; 3] {
    match node.error {
        Some(_) => ERROR_COLOR,
        None => NORMAL_COLOR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, NodeViewModel};

    fn laid_out(graph: Graph) -> GraphViewModel {
        RingLayout.layout(&graph)
    }

    #[test]
    fn layout_of_a_graph_without_nodes_has_no_nodes() {
        assert!(laid_out(Graph::default()).nodes.is_empty());
    }

    #[test]
    fn layout_of_a_graph_with_one_node_puts_it_at_the_center() {
        let graph = Graph {
            nodes: vec![Node {
                id: 0,
                name: "shop".into(),
                error: None,
                dependencies: Vec::new(),
            }],
        };

        let expected = NodeViewModel {
            name: "shop".into(),
            x: 0.0,
            y: 0.0,
            radius: 50.0,
            color: [40, 90, 60],
            error: None,
        };
        assert_eq!(laid_out(graph).nodes, vec![expected]);
    }

    #[test]
    fn layout_of_a_node_with_an_error_is_red_and_carries_the_error() {
        let graph = Graph {
            nodes: vec![Node {
                id: 0,
                name: "shop".into(),
                error: Some("broken Cargo.toml".into()),
                dependencies: Vec::new(),
            }],
        };

        let nodes = laid_out(graph).nodes;

        assert_eq!(nodes[0].color, [200, 40, 40]);
        assert_eq!(nodes[0].error.as_deref(), Some("broken Cargo.toml"));
    }

    fn node(name: &str) -> Node {
        Node {
            id: 0,
            name: name.into(),
            error: None,
            dependencies: Vec::new(),
        }
    }

    fn position(node: &NodeViewModel) -> (f32, f32) {
        (node.x, node.y)
    }

    fn assert_near(actual: (f32, f32), expected: (f32, f32)) {
        let near = (actual.0 - expected.0).abs() < 1e-3 && (actual.1 - expected.1).abs() < 1e-3;
        assert!(near, "expected {expected:?}, got {actual:?}");
    }

    #[test]
    fn layout_of_a_graph_with_two_nodes_puts_them_opposite_on_a_ring() {
        let graph = Graph {
            nodes: vec![node("shop"), node("billing")],
        };

        let nodes = laid_out(graph).nodes;

        assert_near(position(&nodes[0]), (62.5, 0.0));
        assert_near(position(&nodes[1]), (-62.5, 0.0));
    }

    #[test]
    fn layout_of_a_graph_with_six_nodes_leaves_a_gap_between_neighbors() {
        let names = ["shop", "billing", "orders", "users", "stock", "mail"];
        let graph = Graph {
            nodes: names.into_iter().map(node).collect(),
        };

        let nodes = laid_out(graph).nodes;

        for laid_out_node in &nodes {
            let (x, y) = position(laid_out_node);
            assert_near((x.hypot(y), 0.0), (125.0, 0.0));
        }
    }
}
