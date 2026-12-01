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
    /// All uses of the same target add up into one dependency.
    pub(crate) fn depend_on(&mut self, target: usize, reason: &str) {
        let index = match self
            .dependencies
            .iter()
            .position(|dependency| dependency.target == target)
        {
            Some(index) => index,
            None => {
                self.dependencies.push(Dependency {
                    target,
                    ..Dependency::default()
                });
                self.dependencies.len() - 1
            }
        };
        self.dependencies[index].count += 1;
        self.dependencies[index].add_reason(reason);
    }

    /// True when the node's own code includes some of `lines` of `file`; `None` stands for the whole file.
    pub fn holds(&self, file: &str, lines: Option<(usize, usize)>) -> bool {
        let in_folder = self.folder.as_ref().is_some_and(|folder| {
            let rest = file.strip_prefix(folder.as_str());
            folder.is_empty() || rest.is_some_and(|rest| rest.starts_with('/'))
        });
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
