use std::collections::HashMap;
use std::io;

use crate::{Dependency, Graph, Node};

/// Builds a graph whose nodes refer to each other by key, in any order:
/// a reference counts once its key leads to a node.
#[derive(Default)]
pub(crate) struct GraphBuilder {
    nodes: Vec<Node>,
    keys: HashMap<String, usize>,
    references: Vec<(usize, String)>,
}

impl GraphBuilder {
    pub fn add_node(&mut self, name: String) -> usize {
        self.push(name, None)
    }

    pub fn add_error_node(&mut self, name: String, error: io::Error) {
        self.push(name, Some(error.to_string()));
    }

    /// From now on `key` leads to `node`; the first node a key leads to keeps it.
    pub fn lead(&mut self, key: String, node: usize) {
        self.keys.entry(key).or_insert(node);
    }

    pub fn node_of(&self, key: &str) -> Option<usize> {
        self.keys.get(key).copied()
    }

    pub fn refer(&mut self, source: usize, key: String) {
        self.references.push((source, key));
    }

    /// References within one node, and to keys that lead nowhere, are left out.
    pub fn graph(mut self) -> Graph {
        for (source, key) in std::mem::take(&mut self.references) {
            if let Some(target) = self.node_of(&key).filter(|target| *target != source) {
                depend(&mut self.nodes[source], target);
            }
        }
        Graph { nodes: self.nodes }
    }

    fn push(&mut self, name: String, error: Option<String>) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            id,
            name,
            error,
            dependencies: Vec::new(),
        });
        id
    }
}

/// All references from one node to the same target add up into one dependency.
fn depend(source: &mut Node, target: usize) {
    match source
        .dependencies
        .iter_mut()
        .find(|dependency| dependency.target == target)
    {
        Some(dependency) => dependency.count += 1,
        None => source.dependencies.push(Dependency { target, count: 1 }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_to_a_key_added_later_counts_and_repeated_references_add_up() {
        let mut builder = GraphBuilder::default();
        let shop = builder.add_node("shop".to_string());
        builder.refer(shop, "billing".to_string());
        builder.refer(shop, "billing".to_string());
        builder.refer(shop, "shop".to_string());
        builder.refer(shop, "gone".to_string());
        builder.lead("shop".to_string(), shop);
        let billing = builder.add_node("billing".to_string());
        builder.lead("billing".to_string(), billing);

        assert_eq!(
            builder.graph().nodes[shop].dependencies,
            vec![Dependency {
                target: billing,
                count: 2
            }]
        );
    }
}
