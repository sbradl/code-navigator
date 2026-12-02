use serde_json::{Value, json};

use crate::{Dependency, Graph, Node, NodeId};

/// The graph as JSON, to see why nodes depend on each other: every node with
/// its path and source location, and every dependency the scan found, with the
/// names in the code or manifest that make it.
pub struct ExportGraphUseCase;

impl ExportGraphUseCase {
    pub fn handle(&self, graph: &Graph) -> String {
        let path = |node: NodeId| graph.names_to(node).join(" › ");
        let nodes: Vec<Value> = graph
            .nodes
            .iter()
            .map(|node| node_json(node, path(node.id)))
            .collect();
        let dependencies: Vec<Value> = graph
            .nodes
            .iter()
            .flat_map(|node| {
                node.dependencies
                    .iter()
                    .map(move |dependency| (node, dependency))
            })
            .map(|(node, dependency)| {
                dependency_json(dependency, path(node.id), path(dependency.target))
            })
            .collect();
        let export = json!({ "nodes": nodes, "dependencies": dependencies });
        serde_json::to_string_pretty(&export).unwrap_or_default()
    }
}

fn dependency_json(dependency: &Dependency, from: String, to: String) -> Value {
    json!({
        "from": from,
        "to": to,
        "count": dependency.count,
        "because of": dependency.reasons,
    })
}

fn node_json(node: &Node, path: String) -> Value {
    let location = node
        .location
        .as_ref()
        .map(|location| format!("{}:{}", location.file, location.line));
    json!({
        "id": node.id.0,
        "path": path,
        "folder": node.folder,
        "location": location,
        "error": node.error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PerNode;

    #[test]
    fn a_dependency_shows_its_ends_by_path_and_why() {
        let node = |id: usize, name: &str| Node {
            id: NodeId(id),
            name: name.to_string(),
            ..Node::default()
        };
        let mut graph = Graph {
            nodes: PerNode(vec![node(0, "shop"), node(1, "Cart"), node(2, "billing")]),
        };
        graph.nodes[NodeId(0)].children.push(NodeId(1));
        graph.nodes[NodeId(1)].parent = Some(NodeId(0));
        graph.nodes[NodeId(1)].dependencies.push(Dependency {
            target: NodeId(2),
            count: 3,
            reasons: vec!["Invoice".to_string()],
        });

        let export: Value = serde_json::from_str(&ExportGraphUseCase.handle(&graph)).unwrap();

        assert_eq!(
            export["dependencies"][0],
            json!({ "from": "shop › Cart", "to": "billing", "count": 3, "because of": ["Invoice"] })
        );
    }
}
