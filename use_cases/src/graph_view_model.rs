#[derive(Debug, Default, PartialEq)]
pub struct GraphViewModel {
    pub nodes: Vec<NodeViewModel>,
    pub dependencies: Vec<DependencyViewModel>,
}

#[derive(Debug, Default, PartialEq)]
pub struct NodeViewModel {
    /// The node in the graph, to zoom into or select it.
    pub id: usize,
    pub name: String,
    /// The source location, like `src/Cart.cs:12`.
    pub detail: Option<String>,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// red, green, blue
    pub color: [u8; 3],
    pub error: Option<String>,
    pub has_children: bool,
    pub changed: bool,
    /// How many dependencies point to the node.
    pub incoming: usize,
}

/// A line from one shown node to another, as indexes into the nodes.
#[derive(Debug, PartialEq)]
pub struct DependencyViewModel {
    pub from: usize,
    pub to: usize,
    pub count: usize,
    pub width: f32,
}
