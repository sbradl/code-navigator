#[derive(Debug, Default, PartialEq)]
pub struct GraphViewModel {
    pub nodes: Vec<NodeViewModel>,
}

#[derive(Debug, PartialEq)]
pub struct NodeViewModel {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    /// red, green, blue
    pub color: [u8; 3],
    pub error: Option<String>,
}
