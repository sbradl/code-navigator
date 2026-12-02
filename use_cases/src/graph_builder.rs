use std::collections::HashMap;
use std::io;

use crate::{Graph, Node, NodeId, PerNode, SourceLocation};

/// Builds a graph whose nodes refer to each other by key, in any order:
/// a reference counts once its key leads to a node.
#[derive(Default)]
pub(crate) struct GraphBuilder {
    nodes: PerNode<Node>,
    keys: HashMap<String, NodeId>,
    references: Vec<(NodeId, String, &'static str)>,
}

impl GraphBuilder {
    pub fn add_node(&mut self, name: String) -> NodeId {
        self.push(name, None)
    }

    pub fn add_child(&mut self, parent: NodeId, name: String) -> NodeId {
        let child = self.push(name, None);
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
        child
    }

    pub fn set_folder(&mut self, node: NodeId, folder: String) {
        self.nodes[node].folder = Some(folder);
    }

    pub fn set_location(&mut self, node: NodeId, location: SourceLocation) {
        self.nodes[node].location = Some(location);
    }

    pub fn add_error_node(&mut self, name: String, error: &io::Error) {
        self.push(name, Some(error.to_string()));
    }

    pub fn add_error_child(&mut self, parent: NodeId, name: String, error: &io::Error) {
        let child = self.add_child(parent, name);
        self.nodes[child].error = Some(error.to_string());
    }

    /// From now on `key` leads to `node`; the first node a key leads to keeps it.
    pub fn lead(&mut self, key: String, node: NodeId) {
        self.keys.entry(key).or_insert(node);
    }

    pub fn node_of(&self, key: &str) -> Option<NodeId> {
        self.keys.get(key).copied()
    }

    /// `source` uses `target` because of `reason`, like the name of a class.
    pub fn depend(&mut self, source: NodeId, target: NodeId, reason: &str) {
        if source != target {
            self.nodes[source].depend_on(target, reason);
        }
    }

    pub fn refer(&mut self, source: NodeId, key: String) {
        self.refer_because(source, key, MANIFEST);
    }

    /// Like `refer`, for a manifest whose own words say more.
    pub fn refer_because(&mut self, source: NodeId, key: String, reason: &'static str) {
        self.references.push((source, key, reason));
    }

    /// References within one node, and to keys that lead nowhere, are left out.
    pub fn graph(mut self) -> Graph {
        for (source, key, reason) in std::mem::take(&mut self.references) {
            if let Some(target) = self.node_of(&key).filter(|target| *target != source) {
                self.nodes[source].depend_on(target, reason);
            }
        }
        Graph { nodes: self.nodes }
    }

    fn push(&mut self, name: String, error: Option<String>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            id,
            name,
            error,
            ..Node::default()
        });
        id
    }
}

/// References between nodes come from manifests like a .csproj or a package.json.
const MANIFEST: &str = "listed in the manifest";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dependency;

    #[test]
    fn references_count_once_their_key_leads_to_a_node_and_repeated_ones_add_up() {
        let mut builder = GraphBuilder::default();
        let shop = builder.add_node("shop".to_string());
        builder.refer(shop, "billing".to_string());
        builder.refer(shop, "billing".to_string());
        builder.refer(shop, "shop".to_string());
        builder.refer(shop, "gone".to_string());
        builder.lead("shop".to_string(), shop);
        let billing = builder.add_node("billing".to_string());
        builder.lead("billing".to_string(), billing);

        let graph = builder.graph();

        assert_eq!(
            graph.nodes[shop].dependencies,
            vec![Dependency {
                target: billing,
                count: 2,
                reasons: vec![MANIFEST.to_string()],
            }]
        );
    }
}
