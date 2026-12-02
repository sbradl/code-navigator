use std::collections::{BTreeMap, HashMap};

use crate::{DependencyCount, Diff, Node, NodeId};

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

    /// The children of `zoom`, or the top-level nodes when `zoom` is `None`.
    pub fn children_of(&self, zoom: Option<NodeId>) -> Vec<NodeId> {
        match zoom {
            Some(node) => self.nodes[node].children.clone(),
            None => self
                .nodes
                .iter()
                .filter(|node| node.parent.is_none())
                .map(|node| node.id)
                .collect(),
        }
    }

    /// The nodes from the top level down to `node`.
    pub fn path_to(&self, node: NodeId) -> Vec<NodeId> {
        let mut path = vec![node];
        let mut current = node;
        while let Some(parent) = self.nodes[current].parent {
            path.push(parent);
            current = parent;
        }
        path.reverse();
        path
    }

    /// The names from the top level down to `node`; they find the node again after a new scan.
    pub fn names_to(&self, node: NodeId) -> Vec<String> {
        self.path_to(node)
            .into_iter()
            .map(|id| self.nodes[id].name.clone())
            .collect()
    }

    pub fn node_named(&self, names: &[String]) -> Option<NodeId> {
        let mut found = None;
        for name in names {
            found = Some(self.child_named(found, name)?);
        }
        found
    }

    /// The dependencies between `nodes`, from and to positions in `nodes`:
    /// every dependency of a node beneath one of them counts for that one.
    /// None of `nodes` may sit beneath another.
    pub fn dependencies_between(&self, nodes: &[NodeId]) -> Vec<DependencyCount<usize>> {
        let position: HashMap<NodeId, usize> = nodes
            .iter()
            .enumerate()
            .map(|(position, node)| (*node, position))
            .collect();
        let mut counts = BTreeMap::new();
        for node in self
            .nodes
            .iter()
            .filter(|node| !node.dependencies.is_empty())
        {
            self.count_dependencies(node, &position, &mut counts);
        }
        counts
            .into_iter()
            .map(|((from, to), count)| DependencyCount { from, to, count })
            .collect()
    }

    /// Adds the dependencies of `node` to `counts`, between the shown nodes they count for.
    fn count_dependencies(
        &self,
        node: &Node,
        position: &HashMap<NodeId, usize>,
        counts: &mut BTreeMap<(usize, usize), usize>,
    ) {
        let Some(from) = self.shown_as(node.id, position) else {
            return;
        };
        for dependency in &node.dependencies {
            match self.shown_as(dependency.target, position) {
                Some(to) if to != from => {
                    *counts.entry((from, to)).or_default() += dependency.count
                }
                _ => {}
            }
        }
    }

    /// Per parent (`None` for the top level), the dependencies between its children,
    /// counting every dependency beneath them.
    pub fn dependencies_between_siblings(&self) -> HashMap<Option<NodeId>, Vec<DependencyCount>> {
        let mut counts: HashMap<(Option<NodeId>, NodeId, NodeId), usize> = HashMap::new();
        for node in self
            .nodes
            .iter()
            .filter(|node| !node.dependencies.is_empty())
        {
            let path = self.path_to(node.id);
            for dependency in &node.dependencies {
                if let Some(siblings) = siblings_apart(&path, &self.path_to(dependency.target)) {
                    *counts.entry(siblings).or_default() += dependency.count;
                }
            }
        }
        let mut by_parent: HashMap<Option<NodeId>, Vec<DependencyCount>> = HashMap::new();
        for ((parent, from, to), count) in counts {
            let count = DependencyCount { from, to, count };
            by_parent.entry(parent).or_default().push(count);
        }
        by_parent
    }

    /// Per node id: true when the node or a node beneath it holds a change.
    pub fn changed(&self, diff: &Diff) -> Vec<bool> {
        let mut changed = vec![false; self.nodes.len()];
        for (file, range) in diff.changes() {
            for node in self.nodes.iter().filter(|node| node.holds(file, range)) {
                for id in self.path_to(node.id) {
                    changed[id] = true;
                }
            }
        }
        changed
    }

    /// The file or folder holding the code of all `nodes`, relative to the
    /// repository; `None` when that is the repository itself.
    pub fn shared_path(&self, nodes: &[NodeId]) -> Option<String> {
        let paths: Vec<String> = nodes
            .iter()
            .map(|node| self.path_of(*node))
            .collect::<Option<_>>()?;
        let mut shared: Vec<&str> = paths.first()?.split('/').collect();
        for path in &paths[1..] {
            let same = shared
                .iter()
                .zip(path.split('/'))
                .take_while(|(a, b)| *a == b)
                .count();
            shared.truncate(same);
        }
        Some(shared.join("/")).filter(|path| !path.is_empty())
    }

    /// A node with neither file nor folder, like a solution, holds the code of its children.
    fn path_of(&self, node: NodeId) -> Option<String> {
        let node = &self.nodes[node];
        match (&node.location, &node.folder) {
            (Some(location), _) => Some(location.file.clone()),
            (None, Some(folder)) => Some(folder.clone()),
            (None, None) => self.shared_path(&node.children),
        }
    }

    /// True when `node` or a node beneath it holds some of `lines` of `file`.
    pub fn holds_beneath(&self, node: NodeId, file: &str, lines: Option<(usize, usize)>) -> bool {
        self.nodes[node].holds(file, lines)
            || self.nodes[node]
                .children
                .iter()
                .any(|child| self.holds_beneath(*child, file, lines))
    }

    fn child_named(&self, parent: Option<NodeId>, name: &str) -> Option<NodeId> {
        self.children_of(parent)
            .into_iter()
            .find(|child| self.nodes[*child].name == name)
    }

    /// The position of the shown node that `node` is, or sits beneath.
    fn shown_as(&self, node: NodeId, position: &HashMap<NodeId, usize>) -> Option<usize> {
        let mut current = Some(node);
        while let Some(node) = current {
            if let Some(shown) = position.get(&node) {
                return Some(*shown);
            }
            current = self.nodes[node].parent;
        }
        None
    }

    fn add(&mut self, graph: Graph) {
        let earlier = self.nodes.len();
        let new_ids: Vec<NodeId> = graph
            .nodes
            .into_iter()
            .map(|node| {
                self.same_error_node(&node, earlier)
                    .unwrap_or_else(|| self.push(node))
            })
            .collect();
        for node in &mut self.nodes[earlier..] {
            node.parent = node.parent.map(|parent| new_ids[parent]);
            node.children
                .iter_mut()
                .for_each(|child| *child = new_ids[*child]);
            for dependency in &mut node.dependencies {
                dependency.target = new_ids[dependency.target];
            }
        }
    }

    fn same_error_node(&self, node: &Node, earlier: usize) -> Option<NodeId> {
        node.error.as_ref()?;
        self.nodes[..earlier]
            .iter()
            .find(|known| {
                known.parent.is_none() && known.name == node.name && known.error == node.error
            })
            .map(|known| known.id)
    }

    fn push(&mut self, mut node: Node) -> NodeId {
        let id = NodeId(self.nodes.len());
        node.id = id;
        self.nodes.push(node);
        id
    }
}

/// Where two paths from the top level part: the parent and the two children
/// leading to either end. `None` when one path holds the other.
fn siblings_apart(from: &[NodeId], to: &[NodeId]) -> Option<(Option<NodeId>, NodeId, NodeId)> {
    let shared = from.iter().zip(to).take_while(|(a, b)| a == b).count();
    let (from_child, to_child) = (*from.get(shared)?, *to.get(shared)?);
    let parent = shared.checked_sub(1).map(|last| from[last]);
    Some((parent, from_child, to_child))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dependency;
    use crate::test_tree::counted;

    fn node(id: usize, name: &str, error: Option<&str>, dependencies: Vec<Dependency>) -> Node {
        Node {
            id: NodeId(id),
            name: name.to_string(),
            error: error.map(str::to_string),
            dependencies,
            ..Node::default()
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
                        target: NodeId(1),
                        count: 1,
                        ..Dependency::default()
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
                        target: NodeId(2),
                        count: 1,
                        ..Dependency::default()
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

    fn tree() -> Graph {
        // shop > (api > orders, web > cart), billing; cart uses orders twice and billing once
        let mut graph = Graph {
            nodes: vec![
                node(0, "shop", None, vec![]),
                node(1, "api", None, vec![]),
                node(2, "orders", None, vec![]),
                node(3, "web", None, vec![]),
                node(
                    4,
                    "cart",
                    None,
                    vec![
                        Dependency {
                            target: NodeId(2),
                            count: 2,
                            ..Dependency::default()
                        },
                        Dependency {
                            target: NodeId(5),
                            count: 1,
                            ..Dependency::default()
                        },
                    ],
                ),
                node(5, "billing", None, vec![]),
            ],
        };
        for (child, parent) in [(1, 0), (2, 1), (3, 0), (4, 3)] {
            graph.nodes[child].parent = Some(NodeId(parent));
            graph.nodes[parent].children.push(NodeId(child));
        }
        graph
    }

    #[test]
    fn dependencies_between_nodes_count_the_dependencies_of_the_nodes_beneath() {
        let graph = tree();

        assert_eq!(
            graph.dependencies_between(&[NodeId(1), NodeId(3)]),
            vec![counted(1, 0, 2)]
        );
        assert_eq!(
            graph.dependencies_between(&[NodeId(0), NodeId(5)]),
            vec![counted(0, 1, 1)]
        );
    }

    #[test]
    fn children_of_nothing_are_the_top_level_nodes() {
        assert_eq!(tree().children_of(None), vec![NodeId(0), NodeId(5)]);
    }

    #[test]
    fn names_find_the_node_again() {
        let graph = tree();

        assert_eq!(
            graph.node_named(&graph.names_to(NodeId(4))),
            Some(NodeId(4))
        );
    }

    #[test]
    fn a_change_marks_the_node_that_holds_it_and_all_above() {
        let mut graph = tree();
        graph.nodes[2].location = Some(crate::SourceLocation {
            file: "orders.cs".to_string(),
            line: 10,
            last_line: 20,
        });
        let diff = Diff::parse(
            "diff --git a/orders.cs b/orders.cs\n--- a/orders.cs\n+++ b/orders.cs\n@@ -15 +15 @@\n-a\n+b\n",
        );

        assert_eq!(
            graph.changed(&diff),
            vec![true, true, true, false, false, false]
        );
    }

    #[test]
    fn dependencies_between_siblings_count_for_the_children_where_the_paths_part() {
        let siblings = tree().dependencies_between_siblings();

        assert_eq!(
            siblings[&Some(NodeId(0))],
            vec![counted(NodeId(3), NodeId(1), 2)]
        );
        assert_eq!(siblings[&None], vec![counted(NodeId(0), NodeId(5), 1)]);
    }

    #[test]
    fn the_shared_path_is_the_file_or_deepest_folder_holding_all_nodes() {
        let mut graph = tree();
        let at = |file: &str| {
            Some(crate::SourceLocation {
                file: file.to_string(),
                line: 1,
                last_line: 1,
            })
        };
        graph.nodes[2].location = at("shop/api/Orders.cs");
        graph.nodes[4].location = at("shop/web/Cart.cs");
        graph.nodes[5].folder = Some("billing".to_string());

        assert_eq!(
            graph.shared_path(&[NodeId(2)]),
            Some("shop/api/Orders.cs".to_string())
        );
        assert_eq!(
            graph.shared_path(&[NodeId(2), NodeId(4)]),
            Some("shop".to_string())
        );
        assert_eq!(
            graph.shared_path(&[NodeId(0)]),
            Some("shop".to_string()),
            "shop holds only its children"
        );
        assert_eq!(graph.shared_path(&[NodeId(2), NodeId(5)]), None);
    }
}
