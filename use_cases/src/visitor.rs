use std::io;
use std::sync::Arc;

use crate::{Directory, File, Graph};

/// One language: it receives the directories and files of one shared walk, and
/// never walks itself. `folder_path` leads from the repository's own folder,
/// its name included, to the folder at hand. Read errors become part of what
/// the visitor finds, so visiting never fails.
pub trait Visitor {
    fn visit_file(&mut self, folder_path: &[String], file: Arc<dyn File>);
    fn leave_directory(&mut self, _folder_path: &[String]) {}
    /// The graph of everything visited.
    fn graph(self) -> Graph
    where
        Self: Sized;
}

/// Folders that hold installed packages or build output, not code of the repository.
// shortcut: a fixed list, plus hidden folders like .git and .angular; honor .gitignore when other output folders show up as nodes
const LEFT_OUT: [&str; 5] = ["node_modules", "bin", "obj", "artifacts", "dist"];

/// A folder, or part of it, that could not be listed: it belongs to no language.
pub(crate) struct UnreadableFolder {
    pub name: String,
    pub error: io::Error,
}

/// Walks the repository once, handing every directory and file to all `visitors`;
/// returns the folders it could not read.
pub(crate) fn walk(
    repository: &dyn Directory,
    visitors: &mut [&mut dyn Visitor],
) -> Vec<UnreadableFolder> {
    let mut walk = Walk {
        visitors,
        folder_path: Vec::new(),
        unreadable: Vec::new(),
    };
    walk.visit_directory(repository);
    walk.unreadable
}

struct Walk<'a, 'b> {
    visitors: &'a mut [&'b mut dyn Visitor],
    folder_path: Vec<String>,
    unreadable: Vec<UnreadableFolder>,
}

impl Walk<'_, '_> {
    fn visit_directory(&mut self, directory: &dyn Directory) {
        self.folder_path.push(directory.name());
        if let Err(error) = self.visit_contents(directory) {
            let name = directory.name();
            self.unreadable.push(UnreadableFolder { name, error });
        }
        self.tell_visitors(|visitor, folder_path| visitor.leave_directory(folder_path));
        self.folder_path.pop();
    }

    /// The files of `directory` first, then its subdirectories.
    fn visit_contents(&mut self, directory: &dyn Directory) -> io::Result<()> {
        for file in directory.files()? {
            self.tell_visitors(|visitor, folder_path| {
                visitor.visit_file(folder_path, file.clone())
            });
        }
        for subdirectory in directory.directories()? {
            if !is_left_out(&subdirectory.name()) {
                self.visit_directory(subdirectory.as_ref());
            }
        }
        Ok(())
    }

    fn tell_visitors(&mut self, step: impl Fn(&mut dyn Visitor, &[String])) {
        for visitor in self.visitors.iter_mut() {
            step(&mut **visitor, &self.folder_path);
        }
    }
}

pub(crate) fn is_left_out(folder_name: &str) -> bool {
    folder_name.starts_with('.') || LEFT_OUT.contains(&folder_name)
}

/// The name of the folder `folder_path` leads to.
pub(crate) fn folder_name(folder_path: &[String]) -> String {
    folder_path.last().cloned().unwrap_or_default()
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

/// The file name without its extension, and the extension in lowercase.
pub(crate) fn split_extension(file_name: &str) -> (String, String) {
    match file_name.rsplit_once('.') {
        Some((stem, extension)) => (stem.to_string(), extension.to_lowercase()),
        None => (file_name.to_string(), String::new()),
    }
}
