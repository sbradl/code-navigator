use crate::{NodeId, PerNode};

/// Every node of the graph, laid out: children sit inside their parent.
#[derive(Debug, Default, PartialEq)]
pub struct GraphViewModel {
    /// Indexed by node id.
    pub nodes: PerNode<NodeViewModel>,
    pub top_level: Vec<NodeId>,
}

#[derive(Debug, Default, PartialEq)]
pub struct NodeViewModel {
    pub id: NodeId,
    pub name: String,
    /// The source location, like `src/Cart.cs:12`.
    pub detail: Option<String>,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub highlight: Highlight,
    pub error: Option<String>,
    pub children: Vec<NodeId>,
    pub changed: bool,
}

/// Why a node is highlighted; an error outweighs a change.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Highlight {
    #[default]
    None,
    Changed,
    Error,
}

/// A line from one shown node to another, by node id.
#[derive(Debug, PartialEq)]
pub struct DependencyViewModel {
    pub from: NodeId,
    pub to: NodeId,
    pub count: usize,
    pub width: f32,
}
