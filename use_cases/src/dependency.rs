#[derive(Debug, PartialEq)]
pub struct Dependency {
    pub target: usize,
    pub count: usize,
}
