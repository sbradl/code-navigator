use crate::Dependency;

#[derive(Debug, PartialEq)]
pub struct Node {
    pub id: usize,
    pub name: String,
    pub error: Option<String>,
    pub dependencies: Vec<Dependency>,
}
