/// How many times a node uses another, and what in its code or manifest does.
#[derive(Debug, Default, PartialEq)]
pub struct Dependency {
    pub target: usize,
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
