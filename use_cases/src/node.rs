use std::ops::{Deref, DerefMut, Index, IndexMut};

use crate::Dependency;

/// Which node: its place in the graph's list of nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

/// A list with one entry per node, in node id order: reads `list[node]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PerNode<T>(pub Vec<T>);

impl<T> Index<NodeId> for PerNode<T> {
    type Output = T;

    fn index(&self, node: NodeId) -> &T {
        &self.0[node.0]
    }
}

impl<T> IndexMut<NodeId> for PerNode<T> {
    fn index_mut(&mut self, node: NodeId) -> &mut T {
        &mut self.0[node.0]
    }
}

impl<T> Deref for PerNode<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> DerefMut for PerNode<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

impl<T> FromIterator<T> for PerNode<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        PerNode(items.into_iter().collect())
    }
}

impl<T> IntoIterator for PerNode<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a PerNode<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut PerNode<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub error: Option<String>,
    pub dependencies: Vec<Dependency>,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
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
    pub(crate) fn depend_on(&mut self, target: NodeId, reason: &str) {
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
