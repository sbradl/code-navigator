use std::collections::HashMap;

use crate::SourceLocation;
use crate::graph_builder::GraphBuilder;
use crate::source_code::{Declaration, Language};

/// A source file found while walking the repository.
pub(crate) struct SourceFile {
    /// From the repository's folder down, starting with its name.
    pub folder: Vec<String>,
    pub name: String,
    pub content: String,
}

/// A node whose code sits in a folder, like a project or a package.
pub(crate) struct Owner {
    pub node: usize,
    pub folder: Vec<String>,
}

/// Adds every file beneath the owner whose folder holds it most closely, with
/// the folders between, and the classes, functions and methods in the file.
/// Names used in the code lead to classes, and calls to methods; the owner's
/// own ones win, and a method name found twice leads nowhere.
pub(crate) fn add_source_trees(
    builder: &mut GraphBuilder,
    owners: &[Owner],
    files: Vec<SourceFile>,
) {
    let mut tree = SourceTree {
        builder,
        folders: HashMap::new(),
    };
    for file in files {
        if let Some(owner) = closest_owner(owners, &file.folder) {
            tree.add_file(owner, file);
        }
    }
}

fn closest_owner<'a>(owners: &'a [Owner], folder: &[String]) -> Option<&'a Owner> {
    owners
        .iter()
        .filter(|owner| folder.starts_with(&owner.folder))
        .max_by_key(|owner| owner.folder.len())
}

/// The path relative to the repository: without the repository's own folder name.
pub(crate) fn relative(folder: &[String]) -> String {
    folder.get(1..).unwrap_or_default().join("/")
}

struct SourceTree<'a> {
    builder: &'a mut GraphBuilder,
    folders: HashMap<Vec<String>, usize>,
}

impl SourceTree<'_> {
    fn add_file(&mut self, owner: &Owner, file: SourceFile) {
        let parent = self.folder_node(owner, &file.folder);
        let node = self.builder.add_child(parent, file.name.clone());
        let path = match relative(&file.folder) {
            folder if folder.is_empty() => file.name.clone(),
            folder => format!("{folder}/{}", file.name),
        };
        let last_line = file.content.lines().count().max(1);
        self.builder
            .set_location(node, location(&path, 1, last_line));
        let declarations =
            Language::of(&file.name).map(|language| language.declarations(&file.content));
        for declaration in declarations.unwrap_or_default() {
            self.add_declaration(owner.node, node, &path, declaration);
        }
    }

    /// The node of `folder`, with the folders between it and the owner.
    fn folder_node(&mut self, owner: &Owner, folder: &[String]) -> usize {
        if folder.len() <= owner.folder.len() {
            return owner.node;
        }
        if let Some(node) = self.folders.get(folder) {
            return *node;
        }
        let parent = self.folder_node(owner, &folder[..folder.len() - 1]);
        let node = self
            .builder
            .add_child(parent, folder[folder.len() - 1].clone());
        self.builder.set_folder(node, relative(folder));
        self.folders.insert(folder.to_vec(), node);
        node
    }

    fn add_declaration(
        &mut self,
        owner: usize,
        parent: usize,
        path: &str,
        declaration: Declaration,
    ) {
        let node = self.builder.add_child(parent, declaration.name.clone());
        self.builder.set_location(
            node,
            location(path, declaration.line, declaration.last_line),
        );
        self.lead_to(owner, node, &declaration);
        self.refer_from(owner, node, &declaration);
        for member in declaration.members {
            self.add_declaration(owner, node, path, member);
        }
    }

    /// Names lead to types, calls to functions and methods.
    fn lead_to(&mut self, owner: usize, node: usize, declaration: &Declaration) {
        if declaration.is_type {
            self.builder
                .lead(format!("{owner}|type:{}", declaration.name), node);
            self.builder
                .lead(format!("type:{}", declaration.name), node);
        } else {
            let callable = callable_name(&declaration.name);
            self.builder
                .lead_unique(format!("{owner}|call:{callable}"), node);
            self.builder.lead_unique(format!("call:{callable}"), node);
        }
    }

    fn refer_from(&mut self, owner: usize, node: usize, declaration: &Declaration) {
        for name in &declaration.used_names {
            self.builder.refer_to_first(
                node,
                vec![format!("{owner}|type:{name}"), format!("type:{name}")],
            );
        }
        for name in &declaration.called_names {
            self.builder.refer_to_first(
                node,
                vec![format!("{owner}|call:{name}"), format!("call:{name}")],
            );
        }
    }
}

/// `Shop::sell` is called as `sell`.
fn callable_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

fn location(file: &str, line: usize, last_line: usize) -> SourceLocation {
    SourceLocation {
        file: file.to_string(),
        line,
        last_line,
    }
}
