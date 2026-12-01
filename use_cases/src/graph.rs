use crate::Node;

#[derive(Debug, Default, PartialEq)]
pub struct Graph {
    pub nodes: Vec<Node>,
}

impl Graph {
    /// The nodes of all graphs side by side. An error node that an earlier graph
    /// already has shows once: every language finds the same unreadable folder.
    pub fn merged(graphs: impl IntoIterator<Item = Graph>) -> Graph {
        let mut merged = Graph::default();
        for graph in graphs {
            merged.add(graph);
        }
        merged
    }

    fn add(&mut self, graph: Graph) {
        let earlier = self.nodes.len();
        let new_ids: Vec<usize> = graph
            .nodes
            .into_iter()
            .map(|node| {
                self.same_error_node(&node, earlier)
                    .unwrap_or_else(|| self.push(node))
            })
            .collect();
        for node in &mut self.nodes[earlier..] {
            for dependency in &mut node.dependencies {
                dependency.target = new_ids[dependency.target];
            }
        }
    }

    fn same_error_node(&self, node: &Node, earlier: usize) -> Option<usize> {
        node.error.as_ref()?;
        self.nodes[..earlier]
            .iter()
            .position(|known| known.name == node.name && known.error == node.error)
    }

    fn push(&mut self, mut node: Node) -> usize {
        let id = self.nodes.len();
        node.id = id;
        self.nodes.push(node);
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dependency;

    fn node(id: usize, name: &str, error: Option<&str>, dependencies: Vec<Dependency>) -> Node {
        Node {
            id,
            name: name.to_string(),
            error: error.map(str::to_string),
            dependencies,
        }
    }

    #[test]
    fn merged_graphs_renumber_the_later_nodes_and_their_dependencies() {
        let rust = Graph {
            nodes: vec![node(0, "tools", None, vec![])],
        };
        let typescript = Graph {
            nodes: vec![
                node(
                    0,
                    "web",
                    None,
                    vec![Dependency {
                        target: 1,
                        count: 1,
                    }],
                ),
                node(1, "ui", None, vec![]),
            ],
        };

        assert_eq!(
            Graph::merged([rust, typescript]).nodes,
            vec![
                node(0, "tools", None, vec![]),
                node(
                    1,
                    "web",
                    None,
                    vec![Dependency {
                        target: 2,
                        count: 1
                    }]
                ),
                node(2, "ui", None, vec![]),
            ]
        );
    }

    #[test]
    fn the_same_error_node_from_two_graphs_shows_once() {
        let unreadable = || Graph {
            nodes: vec![node(0, "secret", Some("permission denied"), vec![])],
        };

        assert_eq!(Graph::merged([unreadable(), unreadable()]).nodes.len(), 1);
    }
}
