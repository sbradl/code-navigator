use std::io;

use crate::{Graph, Node, NodeId, PerNode, SourceLocation};

/// Builds a graph node by node.
#[derive(Default)]
pub(crate) struct GraphBuilder {
    nodes: PerNode<Node>,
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

    /// `source` uses `target` because of `reason`, like the name of a class.
    pub fn depend(&mut self, source: NodeId, target: NodeId, reason: &str) {
        if source != target {
            self.nodes[source].depend_on(target, reason);
        }
    }

    pub fn graph(self) -> Graph {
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
