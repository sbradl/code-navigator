use std::collections::{HashMap, HashSet};
use std::io;

use crate::{Dependency, Graph, Node, SourceLocation};

/// Builds a graph whose nodes refer to each other by key, in any order:
/// a reference counts once its key leads to a node.
#[derive(Default)]
pub(crate) struct GraphBuilder {
    nodes: Vec<Node>,
    keys: HashMap<String, usize>,
    ambiguous: HashSet<String>,
    /// Each reference counts for the first of its keys that leads to a node.
    references: Vec<(usize, Vec<String>)>,
}

impl GraphBuilder {
    pub fn add_node(&mut self, name: String) -> usize {
        self.push(name, None)
    }

    pub fn add_child(&mut self, parent: usize, name: String) -> usize {
        let child = self.push(name, None);
        self.nodes[child].parent = Some(parent);
        self.nodes[parent].children.push(child);
        child
    }

    pub fn set_folder(&mut self, node: usize, folder: String) {
        self.nodes[node].folder = Some(folder);
    }

    pub fn set_location(&mut self, node: usize, location: SourceLocation) {
        self.nodes[node].location = Some(location);
    }

    pub fn add_error_node(&mut self, name: String, error: io::Error) {
        self.push(name, Some(error.to_string()));
    }

    /// From now on `key` leads to `node`; the first node a key leads to keeps it.
    pub fn lead(&mut self, key: String, node: usize) {
        self.keys.entry(key).or_insert(node);
    }

    /// Like `lead`, but a key that two nodes claim leads nowhere.
    pub fn lead_unique(&mut self, key: String, node: usize) {
        match self.keys.get(&key) {
            Some(known) if *known != node => {
                self.ambiguous.insert(key);
            }
            _ => self.lead(key, node),
        }
    }

    pub fn node_of(&self, key: &str) -> Option<usize> {
        match self.ambiguous.contains(key) {
            true => None,
            false => self.keys.get(key).copied(),
        }
    }

    pub fn refer(&mut self, source: usize, key: String) {
        self.references.push((source, vec![key]));
    }

    pub fn refer_to_first(&mut self, source: usize, keys: Vec<String>) {
        self.references.push((source, keys));
    }

    /// References within one node, and to keys that lead nowhere, are left out.
    pub fn graph(mut self) -> Graph {
        for (source, keys) in std::mem::take(&mut self.references) {
            let target = keys.iter().find_map(|key| self.node_of(key));
            if let Some(target) = target.filter(|target| *target != source) {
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
            ..Node::default()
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
        builder.lead_unique("save".to_string(), shop);
        builder.lead_unique("save".to_string(), billing);
        builder.refer(billing, "save".to_string());

        let graph = builder.graph();

        assert_eq!(
            graph.nodes[shop].dependencies,
            vec![Dependency {
                target: billing,
                count: 2
            }]
        );
        assert_eq!(
            graph.nodes[billing].dependencies,
            vec![],
            "an ambiguous key leads nowhere"
        );
    }
}
