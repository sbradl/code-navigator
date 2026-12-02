use crate::NodeId;

/// How many times a node uses another, and what in its code or manifest does.
#[derive(Debug, Default, PartialEq)]
pub struct Dependency {
    pub target: NodeId,
    pub count: usize,
    /// Up to `MAX_REASONS` different names, like the class name used or `ProjectReference`.
    pub reasons: Vec<String>,
}

const MAX_REASONS: usize = 5;

impl Dependency {
    pub(crate) fn add_reason(&mut self, reason: &str) {
        if self.reasons.len() < MAX_REASONS && !self.reasons.iter().any(|known| known == reason) {
            self.reasons.push(reason.to_string());
        }
    }
}

/// How many dependencies go from one node to another; `End` says how the nodes
/// are given, like a node id or a position in a list of nodes.
#[derive(Debug, PartialEq)]
pub struct DependencyCount<End = NodeId> {
    pub from: End,
    pub to: End,
    pub count: usize,
}
