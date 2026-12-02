use std::collections::HashMap;
use std::hash::Hash;
use std::thread;

use std::sync::Arc;

use crate::graph_builder::GraphBuilder;
use crate::source_code::{Declaration, Language};
use crate::{File, Graph, NodeId, SourceLocation};

/// The source files a visitor finds, to place beneath their owners once all owners are known.
#[derive(Default)]
pub(crate) struct SourceFiles(Vec<SourceFile>);

impl SourceFiles {
    pub fn add(&mut self, folder_path: &[String], file: Arc<dyn File>, language: Language) {
        let folder = folder_path.to_vec();
        self.0.push(SourceFile {
            folder,
            file,
            language,
        });
    }

    /// The graph, with every file beneath its owner, see `add_source_trees`,
    /// and every owner depending on the owners it references because of `reason`.
    pub fn graph(self, mut builder: GraphBuilder, owners: &[Owner], reason: &str) -> Graph {
        add_source_trees(&mut builder, owners, self.0);
        add_references(&mut builder, owners, reason);
        builder.graph()
    }
}

/// References between owners come from manifests like a .csproj or a package.json.
pub(crate) const MANIFEST: &str = "listed in the manifest";

/// A reference listed twice counts twice; one to the owner's own node counts for none.
fn add_references(builder: &mut GraphBuilder, owners: &[Owner], reason: &str) {
    for owner in owners {
        for reference in &owner.references {
            builder.depend(owner.node, owners[*reference].node, reason);
        }
    }
}

/// A source file found while walking the repository.
struct SourceFile {
    /// From the repository's folder down, starting with its name.
    pub folder: Vec<String>,
    pub file: Arc<dyn File>,
    pub language: Language,
}

/// A source file as read: an unreadable one is left out.
// shortcut: show an unreadable source file as an error node when developers miss files
struct ReadFile {
    folder: Vec<String>,
    name: String,
    content: String,
    language: Language,
}

/// A node whose code sits in a folder, like a project or a package.
pub(crate) struct Owner {
    pub node: NodeId,
    pub folder: Vec<String>,
    /// The owners it lists in its manifest, by index; their code is the only other code it can use.
    pub references: Vec<usize>,
}

/// Per item, the positions of the items it lists, matched by key; the first item with a key wins.
pub(crate) fn references_by_key<T, Key: Hash + Eq>(
    items: &[T],
    key: impl Fn(&T) -> Key,
    listed: impl Fn(&T) -> Vec<Key>,
) -> Vec<Vec<usize>> {
    let mut position_of = HashMap::new();
    for (position, item) in items.iter().enumerate() {
        position_of.entry(key(item)).or_insert(position);
    }
    items
        .iter()
        .map(|item| {
            let keys = listed(item).into_iter();
            keys.filter_map(|key| position_of.get(&key).copied())
                .collect()
        })
        .collect()
}

/// Adds every file beneath the owner whose folder holds it most closely, with
/// the folders between, and the classes, functions and methods in the file.
/// Names used in the code lead to classes, and calls to functions and methods,
/// of the owner itself or of the owners it references, directly or through
/// others; the owner's own come first, and a call that could mean two methods counts for none.
fn add_source_trees(builder: &mut GraphBuilder, owners: &[Owner], files: Vec<SourceFile>) {
    let mut tree = SourceTree {
        builder,
        folders: HashMap::new(),
        names: vec![Names::default(); owners.len()],
        uses: Vec::new(),
    };
    let owned: Vec<(usize, SourceFile)> = files
        .into_iter()
        .filter_map(|file| Some((closest_owner(owners, &file.folder)?, file)))
        .collect();
    for (owner, file, declarations) in parsed(owned) {
        tree.add_file(owners, owner, file, declarations);
    }
    tree.resolve(owners);
}

/// Reading and parsing take most of a scan, so every processor core reads and parses its share of the files.
fn parsed(files: Vec<(usize, SourceFile)>) -> Vec<(usize, ReadFile, Vec<Declaration>)> {
    let cores = thread::available_parallelism().map_or(1, |cores| cores.get());
    let share = files.len().div_ceil(cores).max(1);
    let (mut shares, mut files) = (Vec::new(), files);
    while !files.is_empty() {
        let rest = files.split_off(share.min(files.len()));
        shares.push(std::mem::replace(&mut files, rest));
    }
    thread::scope(|scope| {
        let workers: Vec<_> = shares
            .into_iter()
            .map(|share| scope.spawn(move || parse_share(share)))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    })
}

fn parse_share(files: Vec<(usize, SourceFile)>) -> Vec<(usize, ReadFile, Vec<Declaration>)> {
    files
        .into_iter()
        .filter_map(|(owner, file)| {
            let read = ReadFile {
                name: file.file.name(),
                content: file.file.content().ok()?,
                folder: file.folder,
                language: file.language,
            };
            let declarations = declarations_in(&read);
            Some((owner, read, declarations))
        })
        .collect()
}

/// Larger files are generated or minified, like a bundled library: they show, but are not read.
const LARGEST_PARSED_FILE: usize = 1024 * 1024;

fn declarations_in(file: &ReadFile) -> Vec<Declaration> {
    if file.content.len() > LARGEST_PARSED_FILE {
        return Vec::new();
    }
    file.language.declarations(&file.content)
}

fn closest_owner(owners: &[Owner], folder: &[String]) -> Option<usize> {
    (0..owners.len())
        .filter(|owner| folder.starts_with(&owners[*owner].folder))
        .max_by_key(|owner| owners[*owner].folder.len())
}

/// The path relative to the repository: without the repository's own folder name.
pub(crate) fn relative(folder: &[String]) -> String {
    folder.get(1..).unwrap_or_default().join("/")
}

/// The path of a file relative to the repository, like `shop/Cargo.toml`.
pub(crate) fn relative_file(folder: &[String], file_name: &str) -> String {
    match relative(folder) {
        folder if folder.is_empty() => file_name.to_string(),
        folder => format!("{folder}/{file_name}"),
    }
}

/// The types and callables an owner declares; a callable name declared twice leads nowhere.
#[derive(Clone, Default)]
struct Names {
    types: HashMap<String, NodeId>,
    callables: HashMap<String, Option<NodeId>>,
}

/// What a declaration's code uses, to resolve once all owners are known.
struct Uses {
    node: NodeId,
    owner: usize,
    used: Vec<String>,
    called: Vec<String>,
}

struct SourceTree<'a> {
    builder: &'a mut GraphBuilder,
    folders: HashMap<Vec<String>, NodeId>,
    names: Vec<Names>,
    uses: Vec<Uses>,
}

impl SourceTree<'_> {
    fn add_file(
        &mut self,
        owners: &[Owner],
        owner: usize,
        file: ReadFile,
        declarations: Vec<Declaration>,
    ) {
        let parent = self.folder_node(&owners[owner], &file.folder);
        let node = self.builder.add_child(parent, file.name.clone());
        let path = relative_file(&file.folder, &file.name);
        let last_line = file.content.lines().count().max(1);
        self.builder
            .set_location(node, location(&path, 1, last_line));
        for declaration in declarations {
            self.add_declaration(owner, node, &path, declaration);
        }
    }

    /// The node of `folder`, with the folders between it and the owner.
    fn folder_node(&mut self, owner: &Owner, folder: &[String]) -> NodeId {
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
        parent: NodeId,
        path: &str,
        declaration: Declaration,
    ) {
        let node = self.builder.add_child(parent, declaration.name.clone());
        self.builder.set_location(
            node,
            location(path, declaration.line, declaration.last_line),
        );
        self.name(owner, node, &declaration);
        self.uses.push(Uses {
            node,
            owner,
            used: declaration.used_names.into_iter().collect(),
            called: declaration.called_names.into_iter().collect(),
        });
        for member in declaration.members {
            self.add_declaration(owner, node, path, member);
        }
    }

    fn name(&mut self, owner: usize, node: NodeId, declaration: &Declaration) {
        let names = &mut self.names[owner];
        if declaration.is_type {
            names.types.entry(declaration.name.clone()).or_insert(node);
            return;
        }
        let callable = callable_name(&declaration.name).to_string();
        names
            .callables
            .entry(callable)
            .and_modify(|known| *known = known.filter(|known| *known == node))
            .or_insert(Some(node));
    }

    fn resolve(&mut self, owners: &[Owner]) {
        let visible: Vec<Vec<usize>> = (0..owners.len())
            .map(|owner| visible_from(owners, owner))
            .collect();
        for uses in std::mem::take(&mut self.uses) {
            let visible = &visible[uses.owner];
            for name in &uses.used {
                if let Some(target) = visible
                    .iter()
                    .find_map(|owner| self.names[*owner].types.get(name))
                {
                    self.builder.depend(uses.node, *target, name);
                }
            }
            for name in &uses.called {
                if let Some(target) = self.callable(visible, name) {
                    self.builder.depend(uses.node, target, name);
                }
            }
        }
    }

    /// The owner's own callable, else the only one among the referenced owners.
    fn callable(&self, visible: &[usize], name: &str) -> Option<NodeId> {
        if let Some(own) = self.names[visible[0]].callables.get(name) {
            return *own;
        }
        let mut found = visible[1..]
            .iter()
            .filter_map(|owner| self.names[*owner].callables.get(name));
        match (found.next(), found.next()) {
            (Some(only), None) => *only,
            _ => None,
        }
    }
}

/// The owner first, then every owner it references, directly or through others.
fn visible_from(owners: &[Owner], owner: usize) -> Vec<usize> {
    let mut visible = vec![owner];
    let mut index = 0;
    while index < visible.len() {
        for reference in &owners[visible[index]].references {
            if !visible.contains(reference) {
                visible.push(*reference);
            }
        }
        index += 1;
    }
    visible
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dependency;

    #[test]
    fn references_listed_twice_count_twice_and_one_to_the_own_node_counts_for_none() {
        let mut builder = GraphBuilder::default();
        let shop = builder.add_node("shop".to_string());
        let billing = builder.add_node("billing".to_string());
        let owner = |node, references| Owner {
            node,
            folder: Vec::new(),
            references,
        };
        let owners = [owner(shop, vec![1, 1, 0]), owner(billing, vec![])];

        let graph = SourceFiles::default().graph(builder, &owners, MANIFEST);

        assert_eq!(
            graph.nodes[shop].dependencies,
            vec![Dependency {
                target: billing,
                count: 2,
                reasons: vec![MANIFEST.to_string()],
            }]
        );
    }
}
