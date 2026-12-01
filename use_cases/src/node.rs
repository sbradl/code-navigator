use crate::Dependency;

#[derive(Debug, Default, PartialEq)]
pub struct Node {
    pub id: usize,
    pub name: String,
    pub error: Option<String>,
    pub dependencies: Vec<Dependency>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// The folder that holds the node's code, relative to the repository, `/` separated.
    pub folder: Option<String>,
    pub location: Option<SourceLocation>,
}

/// Where a file, class or method sits: lines `line` to `last_line`, counted from 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceLocation {
    /// Relative to the repository, `/` separated.
    pub file: String,
    pub line: usize,
    pub last_line: usize,
}

impl Node {
    /// True when the node's own code includes some of `lines` of `file`; `None` stands for the whole file.
    pub fn holds(&self, file: &str, lines: Option<(usize, usize)>) -> bool {
        let in_folder = self
            .folder
            .as_ref()
            .is_some_and(|folder| folder.is_empty() || file.starts_with(&format!("{folder}/")));
        in_folder
            || self
                .location
                .as_ref()
                .is_some_and(|location| location.holds(file, lines))
    }
}

impl SourceLocation {
    fn holds(&self, file: &str, lines: Option<(usize, usize)>) -> bool {
        self.file == file
            && lines.is_none_or(|(first, last)| first <= self.last_line && self.line <= last)
    }
}
