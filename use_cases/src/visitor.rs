use std::io;
use std::sync::Arc;

use crate::{Directory, File, Graph};

/// Read errors become part of what the visitor finds, so visiting never fails.
pub trait Visitor {
    fn visit_directory(&mut self, directory: &dyn Directory);
    fn visit_file(&mut self, file: Arc<dyn File>);
    /// The graph of everything visited.
    fn graph(self) -> Graph
    where
        Self: Sized;
}

/// Folders that hold installed packages or build output, not code of the repository.
// shortcut: a fixed list, plus hidden folders like .git and .angular; honor .gitignore when other output folders show up as nodes
const LEFT_OUT: [&str; 5] = ["node_modules", "bin", "obj", "artifacts", "dist"];

/// Visits the files of `directory`, then its subdirectories.
pub(crate) fn visit_contents(
    visitor: &mut impl Visitor,
    directory: &dyn Directory,
) -> io::Result<()> {
    for file in directory.files()? {
        visitor.visit_file(file);
    }
    for subdirectory in directory.directories()? {
        if !is_left_out(&subdirectory.name()) {
            visitor.visit_directory(subdirectory.as_ref());
        }
    }
    Ok(())
}

pub(crate) fn is_left_out(folder_name: &str) -> bool {
    folder_name.starts_with('.') || LEFT_OUT.contains(&folder_name)
}

/// The folder a relative `path` leads to from `folder`, `\` or `/` separated;
/// `None` when it climbs above the folder that holds the repository.
pub(crate) fn follow(folder: &[String], path: &str) -> Option<Vec<String>> {
    let mut target = folder.to_vec();
    for step in path.split(['/', '\\']) {
        match step {
            "" | "." => {}
            ".." => {
                target.pop()?;
            }
            name => target.push(name.to_string()),
        }
    }
    Some(target)
}
