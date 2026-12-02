use std::io;
use std::rc::Rc;
use std::sync::Arc;

use crate::visitor::{Visitor, walk};
use crate::{DependencyCount, Directory, File, NodeId};

#[derive(Clone)]
pub struct StubDirectory {
    name: String,
    directories: Vec<StubDirectory>,
    files: Vec<StubFile>,
    unreadable: bool,
}

impl StubDirectory {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            directories: Vec::new(),
            files: Vec::new(),
            unreadable: false,
        }
    }

    pub fn unreadable(name: &str) -> Self {
        Self {
            unreadable: true,
            ..Self::new(name)
        }
    }

    fn check_readable(&self) -> io::Result<()> {
        if self.unreadable {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "permission denied",
            ));
        }
        Ok(())
    }

    pub fn with_file(mut self, name: &str, content: &str) -> Self {
        self.files.push(StubFile {
            name: name.to_string(),
            content: content.to_string(),
        });
        self
    }

    pub fn with_directory(mut self, directory: StubDirectory) -> Self {
        self.directories.push(directory);
        self
    }
}

impl Directory for StubDirectory {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn directories(&self) -> io::Result<Vec<Rc<dyn Directory>>> {
        self.check_readable()?;
        Ok(self
            .directories
            .iter()
            .map(|directory| Rc::new(directory.clone()) as Rc<dyn Directory>)
            .collect())
    }

    fn files(&self) -> io::Result<Vec<Arc<dyn File>>> {
        self.check_readable()?;
        Ok(self
            .files
            .iter()
            .map(|file| Arc::new(file.clone()) as Arc<dyn File>)
            .collect())
    }
}

#[derive(Clone)]
pub struct StubFile {
    name: String,
    content: String,
}

impl File for StubFile {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn content(&self) -> io::Result<String> {
        Ok(self.content.clone())
    }
}

/// The graph a visitor of type `V` builds from one walk over `root`.
pub fn walked_graph<V: Visitor + Default + 'static>(root: &StubDirectory) -> crate::Graph {
    let mut visitors: [Box<dyn Visitor>; 1] = [Box::new(V::default())];
    walk(root, &mut visitors);
    let [visitor] = visitors;
    visitor.graph()
}

/// The names of the top-level nodes.
pub fn names_of(graph: &crate::Graph) -> Vec<&str> {
    names_beneath(graph, None)
}

pub fn names_beneath(graph: &crate::Graph, node: Option<NodeId>) -> Vec<&str> {
    graph
        .children_of(node)
        .into_iter()
        .map(|child| graph.nodes[child].name.as_str())
        .collect()
}

/// The dependencies between the top-level nodes, from and to positions among them.
pub fn top_level_dependencies(graph: &crate::Graph) -> Vec<DependencyCount<usize>> {
    graph.dependencies_between(&graph.children_of(None))
}

pub fn counted<End>(from: End, to: End, count: usize) -> DependencyCount<End> {
    DependencyCount { from, to, count }
}
