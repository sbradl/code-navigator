use std::collections::HashMap;
use std::io;

use crate::{Dependency, Directory, File, Graph, Node, Visitor};

#[derive(Default)]
pub struct RustVisitor {
    nodes: Vec<Node>,
    path_dependencies: Vec<PathDependency>,
    crate_folders: Vec<(Vec<String>, usize)>,
    folder_path: Vec<String>,
    workspace_depth: usize,
    workspace_node: usize,
    workspace_members: Vec<String>,
    workspace_paths: HashMap<String, Vec<String>>,
}

/// A crate's Cargo.toml naming another crate of the repository with a `path`,
/// directly or through `workspace = true`.
struct PathDependency {
    source: usize,
    target_folder: Vec<String>,
}

impl RustVisitor {
    pub fn graph(mut self) -> Graph {
        self.resolve_path_dependencies();
        Graph { nodes: self.nodes }
    }
}

impl Visitor for RustVisitor {
    fn visit_directory(&mut self, directory: &dyn Directory) {
        self.folder_path.push(directory.name());
        if let Err(error) = self.visit_contents(directory) {
            self.add_error_node(error);
        }
        self.folder_path.pop();
        if self.folder_path.len() < self.workspace_depth {
            self.leave_workspace();
        }
    }

    fn visit_file(&mut self, file: &dyn File) {
        match file.content().and_then(|content| parse_manifest(&content)) {
            Ok(manifest) => self.visit_manifest(&manifest),
            Err(error) => self.add_error_node(error),
        }
    }
}

impl RustVisitor {
    fn visit_manifest(&mut self, manifest: &toml::Table) {
        if manifest.contains_key("workspace") {
            self.enter_workspace(manifest);
        } else if self.is_workspace_member() {
            self.add_crate(manifest, self.workspace_node);
        } else {
            let node = self.add_node(package_name(manifest), None);
            self.add_crate(manifest, node);
        }
    }

    fn add_node(&mut self, name: String, error: Option<String>) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            id,
            name,
            error,
            dependencies: Vec::new(),
        });
        id
    }

    /// The crate in the current folder belongs to `node`.
    fn add_crate(&mut self, manifest: &toml::Table, node: usize) {
        self.crate_folders.push((self.folder_path.clone(), node));
        self.record_path_dependencies(manifest, node);
    }

    fn record_path_dependencies(&mut self, manifest: &toml::Table, source: usize) {
        let target_folders: Vec<_> = dependencies(manifest)
            .filter_map(|(name, specification)| self.target_folder(name, specification))
            .collect();
        self.path_dependencies
            .extend(
                target_folders
                    .into_iter()
                    .map(|target_folder| PathDependency {
                        source,
                        target_folder,
                    }),
            );
    }

    fn target_folder(&self, name: &str, specification: &toml::Value) -> Option<Vec<String>> {
        match path_of(specification) {
            Some(path) => follow(&self.folder_path, path),
            None if is_inherited(specification) => self.workspace_paths.get(name).cloned(),
            None => None,
        }
    }

    fn resolve_path_dependencies(&mut self) {
        for path_dependency in std::mem::take(&mut self.path_dependencies) {
            if let Some(target) = self
                .crate_in(&path_dependency.target_folder)
                .filter(|target| *target != path_dependency.source)
            {
                add_path_dependency(&mut self.nodes[path_dependency.source], target);
            }
        }
    }

    fn crate_in(&self, folder: &[String]) -> Option<usize> {
        self.crate_folders
            .iter()
            .find(|(crate_folder, _)| *crate_folder == folder)
            .map(|(_, id)| *id)
    }

    fn add_error_node(&mut self, error: io::Error) {
        // shortcut: errors inside a workspace are left out, until they become child nodes
        if self.is_inside_workspace() {
            return;
        }
        self.add_node(self.folder_name(), Some(error.to_string()));
    }

    fn visit_contents(&mut self, directory: &dyn Directory) -> io::Result<()> {
        if let Some(manifest) = manifest_of(directory)? {
            self.visit_file(manifest.as_ref());
        }
        self.visit_subdirectories(directory)
    }

    fn visit_subdirectories(&mut self, directory: &dyn Directory) -> io::Result<()> {
        for subdirectory in directory.directories()? {
            self.visit_directory(subdirectory.as_ref());
        }
        Ok(())
    }

    fn enter_workspace(&mut self, manifest: &toml::Table) {
        self.workspace_node = self.add_node(self.folder_name(), None);
        self.workspace_depth = self.folder_path.len();
        self.workspace_members = workspace_members(manifest);
        self.workspace_paths = self.workspace_paths_in(manifest);
        self.add_crate(manifest, self.workspace_node);
    }

    /// The paths in `[workspace.dependencies]` lead from the workspace's own folder.
    fn workspace_paths_in(&self, manifest: &toml::Table) -> HashMap<String, Vec<String>> {
        manifest
            .get("workspace")
            .and_then(|workspace| workspace.get("dependencies"))
            .and_then(|dependencies| dependencies.as_table())
            .into_iter()
            .flatten()
            .filter_map(|(name, specification)| {
                let folder = follow(&self.folder_path, path_of(specification)?)?;
                Some((name.clone(), folder))
            })
            .collect()
    }

    fn leave_workspace(&mut self) {
        self.workspace_depth = 0;
        self.workspace_members.clear();
        self.workspace_paths.clear();
    }

    fn is_inside_workspace(&self) -> bool {
        self.workspace_depth > 0
    }

    fn is_workspace_member(&self) -> bool {
        let path_in_workspace = self.folder_path[self.workspace_depth..].join("/");
        self.workspace_members
            .iter()
            .any(|member| matches_member(member, &path_in_workspace))
    }

    fn folder_name(&self) -> String {
        self.folder_path.last().cloned().unwrap_or_default()
    }
}

/// A member is a path or a glob pattern like `crates/*`; an invalid pattern matches nothing.
fn matches_member(member: &str, path_in_workspace: &str) -> bool {
    // like Cargo: `*` stays within one folder level
    let one_level = glob::MatchOptions {
        require_literal_separator: true,
        ..Default::default()
    };
    glob::Pattern::new(member)
        .is_ok_and(|pattern| pattern.matches_with(path_in_workspace, one_level))
}

/// All path dependencies from one node to the same target add up into one dependency.
fn add_path_dependency(source: &mut Node, target: usize) {
    match source
        .dependencies
        .iter_mut()
        .find(|dependency| dependency.target == target)
    {
        Some(dependency) => dependency.count += 1,
        None => source.dependencies.push(Dependency { target, count: 1 }),
    }
}

fn manifest_of(directory: &dyn Directory) -> io::Result<Option<Box<dyn File>>> {
    Ok(directory
        .files()?
        .into_iter()
        .find(|file| file.name() == "Cargo.toml"))
}

fn workspace_members(manifest: &toml::Table) -> Vec<String> {
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(|members| members.as_array())
        .into_iter()
        .flatten()
        .filter_map(|member| member.as_str())
        .map(str::to_string)
        .collect()
}

fn dependencies(manifest: &toml::Table) -> impl Iterator<Item = (&String, &toml::Value)> {
    dependency_sections(manifest)
        .filter_map(|dependencies| dependencies.as_table())
        .flatten()
}

fn path_of(specification: &toml::Value) -> Option<&str> {
    specification.get("path").and_then(|path| path.as_str())
}

fn is_inherited(specification: &toml::Value) -> bool {
    specification
        .get("workspace")
        .and_then(|workspace| workspace.as_bool())
        == Some(true)
}

/// The folder a relative `path` leads to from `folder`; `None` when it climbs above the folder that holds the repository.
fn follow(folder: &[String], path: &str) -> Option<Vec<String>> {
    let mut target = folder.to_vec();
    for step in path.split('/') {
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

const DEPENDENCY_SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

fn dependency_sections(manifest: &toml::Table) -> impl Iterator<Item = &toml::Value> {
    let top_level = DEPENDENCY_SECTIONS
        .into_iter()
        .filter_map(|section| manifest.get(section));
    let platform_only = manifest
        .get("target")
        .and_then(|platforms| platforms.as_table())
        .into_iter()
        .flatten()
        .flat_map(|(_, platform)| {
            DEPENDENCY_SECTIONS
                .into_iter()
                .filter_map(|section| platform.get(section))
        });
    top_level.chain(platform_only)
}

fn package_name(manifest: &toml::Table) -> String {
    manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(|name| name.as_str())
        .unwrap_or_default()
        .to_string()
}

fn parse_manifest(content: &str) -> io::Result<toml::Table> {
    content
        .parse()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Dependency;

    #[derive(Clone)]
    struct StubDirectory {
        name: String,
        directories: Vec<StubDirectory>,
        files: Vec<StubFile>,
        unreadable: bool,
    }

    impl StubDirectory {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                directories: Vec::new(),
                files: Vec::new(),
                unreadable: false,
            }
        }

        fn unreadable(name: &str) -> Self {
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

        fn with_file(mut self, name: &str, content: &str) -> Self {
            self.files.push(StubFile {
                name: name.to_string(),
                content: content.to_string(),
            });
            self
        }

        fn with_directory(mut self, directory: StubDirectory) -> Self {
            self.directories.push(directory);
            self
        }
    }

    impl Directory for StubDirectory {
        fn name(&self) -> String {
            self.name.clone()
        }

        fn directories(&self) -> io::Result<Vec<Box<dyn Directory>>> {
            self.check_readable()?;
            Ok(self
                .directories
                .iter()
                .map(|directory| Box::new(directory.clone()) as Box<dyn Directory>)
                .collect())
        }

        fn files(&self) -> io::Result<Vec<Box<dyn File>>> {
            self.check_readable()?;
            Ok(self
                .files
                .iter()
                .map(|file| Box::new(file.clone()) as Box<dyn File>)
                .collect())
        }
    }

    #[derive(Clone)]
    struct StubFile {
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

    fn top_level_nodes_of(root: &StubDirectory) -> Vec<Node> {
        graph_of(root).nodes
    }

    fn node(id: usize, name: &str) -> Node {
        Node {
            id,
            name: name.to_string(),
            error: None,
            dependencies: Vec::new(),
        }
    }

    #[test]
    fn a_single_crate_is_a_top_level_node_named_after_its_package() {
        let root =
            StubDirectory::new("my-repo").with_file("Cargo.toml", "[package]\nname = \"shop\"\n");

        assert_eq!(top_level_nodes_of(&root), vec![node(0, "shop")]);
    }

    #[test]
    fn a_workspace_is_a_top_level_node_named_after_its_folder() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
            .with_directory(
                StubDirectory::new("api")
                    .with_file("Cargo.toml", "[package]\nname = \"shop-api\"\n"),
            );

        assert_eq!(top_level_nodes_of(&root), vec![node(0, "shop")]);
    }

    #[test]
    fn crates_without_a_workspace_are_each_a_top_level_node() {
        let root = StubDirectory::new("tools")
            .with_file("README.md", "# Tools\n")
            .with_directory(
                StubDirectory::new("cli")
                    .with_file("Cargo.toml", "[package]\nname = \"tools-cli\"\n"),
            )
            .with_directory(
                StubDirectory::new("lib")
                    .with_file("Cargo.toml", "[package]\nname = \"tools-lib\"\n"),
            );

        assert_eq!(
            top_level_nodes_of(&root),
            vec![node(0, "tools-cli"), node(1, "tools-lib")]
        );
    }

    #[test]
    fn each_node_gets_its_own_id() {
        let root = StubDirectory::new("tools")
            .with_directory(
                StubDirectory::new("cli")
                    .with_file("Cargo.toml", "[package]\nname = \"tools-cli\"\n"),
            )
            .with_directory(
                StubDirectory::new("lib")
                    .with_file("Cargo.toml", "[package]\nname = \"tools-lib\"\n"),
            );

        let ids: Vec<usize> = top_level_nodes_of(&root)
            .iter()
            .map(|node| node.id)
            .collect();

        assert_eq!(ids, vec![0, 1]);
    }

    #[test]
    fn a_crate_that_is_no_member_of_the_workspace_is_a_top_level_node_of_its_own() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
            .with_directory(
                StubDirectory::new("api")
                    .with_file("Cargo.toml", "[package]\nname = \"shop-api\"\n"),
            )
            .with_directory(
                StubDirectory::new("tools")
                    .with_file("Cargo.toml", "[package]\nname = \"shop-tools\"\n"),
            );

        assert_eq!(
            top_level_nodes_of(&root),
            vec![node(0, "shop"), node(1, "shop-tools")]
        );
    }

    #[test]
    fn crates_matched_by_a_member_pattern_belong_to_the_workspace() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
            .with_directory(
                StubDirectory::new("crates")
                    .with_directory(
                        StubDirectory::new("api")
                            .with_file("Cargo.toml", "[package]\nname = \"shop-api\"\n"),
                    )
                    .with_directory(
                        StubDirectory::new("web")
                            .with_file("Cargo.toml", "[package]\nname = \"shop-web\"\n"),
                    ),
            );

        assert_eq!(top_level_nodes_of(&root), vec![node(0, "shop")]);
    }

    #[test]
    fn a_crate_beside_a_workspace_folder_is_no_member_of_it() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("backend")
                    .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
                    .with_directory(
                        StubDirectory::new("api")
                            .with_file("Cargo.toml", "[package]\nname = \"backend-api\"\n"),
                    ),
            )
            .with_directory(
                StubDirectory::new("tools").with_directory(
                    StubDirectory::new("api")
                        .with_file("Cargo.toml", "[package]\nname = \"tools-api\"\n"),
                ),
            );

        assert_eq!(
            top_level_nodes_of(&root),
            vec![node(0, "backend"), node(1, "tools-api")]
        );
    }

    #[test]
    fn a_member_pattern_matches_only_one_folder_level() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
            .with_directory(
                StubDirectory::new("crates").with_directory(
                    StubDirectory::new("nested").with_directory(
                        StubDirectory::new("deep")
                            .with_file("Cargo.toml", "[package]\nname = \"shop-deep\"\n"),
                    ),
                ),
            );

        assert_eq!(
            top_level_nodes_of(&root),
            vec![node(0, "shop"), node(1, "shop-deep")]
        );
    }

    fn graph_of(root: &StubDirectory) -> Graph {
        let mut visitor = RustVisitor::default();
        visitor.visit_directory(root);
        visitor.graph()
    }

    #[test]
    fn the_graph_of_a_single_crate_has_one_node_named_after_its_package() {
        let root =
            StubDirectory::new("my-repo").with_file("Cargo.toml", "[package]\nname = \"shop\"\n");

        assert_eq!(graph_of(&root).nodes, vec![node(0, "shop")]);
    }

    fn assert_error_node_then_shop(nodes: &[Node]) {
        let names: Vec<&str> = nodes.iter().map(|node| node.name.as_str()).collect();
        assert_eq!(names, vec!["billing", "shop"]);
        assert!(
            nodes[0]
                .error
                .as_deref()
                .is_some_and(|error| !error.is_empty())
        );
        assert_eq!(nodes[1].error, None);
    }

    #[test]
    fn a_broken_crate_does_not_hide_the_others() {
        let root = StubDirectory::new("my-repo")
            .with_directory(StubDirectory::new("billing").with_file("Cargo.toml", "[package"))
            .with_directory(
                StubDirectory::new("shop").with_file("Cargo.toml", "[package]\nname = \"shop\"\n"),
            );

        assert_error_node_then_shop(&graph_of(&root).nodes);
    }

    #[test]
    fn an_unreadable_folder_does_not_hide_the_others() {
        let root = StubDirectory::new("my-repo")
            .with_directory(StubDirectory::unreadable("billing"))
            .with_directory(
                StubDirectory::new("shop").with_file("Cargo.toml", "[package]\nname = \"shop\"\n"),
            );

        assert_error_node_then_shop(&graph_of(&root).nodes);
    }

    #[test]
    fn an_unreadable_folder_inside_a_workspace_is_left_out_of_the_graph() {
        let root = StubDirectory::new("my-repo")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"shop\"]\n")
            .with_directory(
                StubDirectory::new("shop").with_file("Cargo.toml", "[package]\nname = \"shop\"\n"),
            )
            .with_directory(StubDirectory::unreadable("target"));

        assert_eq!(graph_of(&root).nodes, vec![node(0, "my-repo")]);
    }

    #[test]
    fn a_broken_member_of_a_workspace_is_left_out_of_the_graph() {
        let root = StubDirectory::new("my-repo")
            .with_file(
                "Cargo.toml",
                "[workspace]\nmembers = [\"shop\", \"billing\"]\n",
            )
            .with_directory(
                StubDirectory::new("shop").with_file("Cargo.toml", "[package]\nname = \"shop\"\n"),
            )
            .with_directory(StubDirectory::new("billing").with_file("Cargo.toml", "[package"));

        assert_eq!(graph_of(&root).nodes, vec![node(0, "my-repo")]);
    }

    #[test]
    fn a_crate_that_lists_another_crate_with_a_path_depends_on_it_once() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_listed_under_dev_dependencies_with_a_path_is_a_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dev-dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_listed_under_build_dependencies_with_a_path_is_a_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[build-dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_listed_under_a_platform_only_dependencies_section_with_a_path_is_a_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[target.'cfg(windows)'.dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_listed_under_a_platform_only_dev_dependencies_section_with_a_path_is_a_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[target.'cfg(windows)'.dev-dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_listed_under_a_platform_only_build_dependencies_section_with_a_path_is_a_dependency()
    {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[target.'cfg(windows)'.build-dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_that_lists_the_same_crate_in_two_sections_depends_on_it_with_a_count_of_two() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../billing\" }\n\n[dev-dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 0,
                count: 2
            }]
        );
    }

    #[test]
    fn a_path_that_leads_nowhere_gives_no_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../gone\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(shop.dependencies, vec![]);
    }

    #[test]
    fn a_path_that_leads_outside_the_repository_gives_no_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(shop.dependencies, vec![]);
    }

    #[test]
    fn a_path_to_a_broken_crate_gives_no_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(StubDirectory::new("billing").with_file("Cargo.toml", "[package"))
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../billing\" }\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(shop.dependencies, vec![]);
    }

    #[test]
    fn a_crate_depends_on_a_crate_that_the_scanner_finds_after_it() {
        let root = StubDirectory::new("my-repo")
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../billing\" }\n",
            ))
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            );

        let shop = &graph_of(&root).nodes[0];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 1,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_from_the_internet_gives_no_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            )
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop\"\n\n[dependencies]\nbilling = \"1\"\n",
            ));

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(shop.dependencies, vec![]);
    }

    #[test]
    fn two_workspace_members_listing_the_same_outside_node_give_one_dependency_with_a_count_of_two()
    {
        let member = |name: &str| {
            StubDirectory::new(name).with_file(
                "Cargo.toml",
                &format!(
                    "[package]\nname = \"shop-{name}\"\n\n[dependencies]\nbilling = {{ path = \"../../billing\" }}\n"
                ),
            )
        };
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("shop")
                    .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\", \"web\"]\n")
                    .with_directory(member("api"))
                    .with_directory(member("web")),
            )
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            );

        let shop = &graph_of(&root).nodes[0];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 1,
                count: 2
            }]
        );
    }

    #[test]
    fn a_dependency_between_members_of_the_same_workspace_does_not_show() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\", \"web\"]\n")
            .with_directory(
                StubDirectory::new("api")
                    .with_file("Cargo.toml", "[package]\nname = \"shop-api\"\n"),
            )
            .with_directory(StubDirectory::new("web").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop-web\"\n\n[dependencies]\nshop-api = { path = \"../api\" }\n",
            ));

        let shop = &graph_of(&root).nodes[0];

        assert_eq!(shop.dependencies, vec![]);
    }

    #[test]
    fn a_crate_that_lists_a_member_of_another_workspace_depends_on_that_workspaces_node() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("backend")
                    .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
                    .with_directory(
                        StubDirectory::new("api")
                            .with_file("Cargo.toml", "[package]\nname = \"backend-api\"\n"),
                    ),
            )
            .with_directory(StubDirectory::new("tools").with_file(
                "Cargo.toml",
                "[package]\nname = \"tools\"\n\n[dependencies]\nbackend-api = { path = \"../backend/api\" }\n",
            ));

        let tools = &graph_of(&root).nodes[1];

        assert_eq!(
            tools.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn a_member_that_lists_a_crate_with_workspace_true_follows_the_path_in_the_workspaces_cargo_toml()
     {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("shop")
                    .with_file(
                        "Cargo.toml",
                        "[workspace]\nmembers = [\"api\"]\n\n[workspace.dependencies]\nbilling = { path = \"../billing\" }\n",
                    )
                    .with_directory(StubDirectory::new("api").with_file(
                        "Cargo.toml",
                        "[package]\nname = \"shop-api\"\n\n[dependencies]\nbilling = { workspace = true }\n",
                    )),
            )
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            );

        let shop = &graph_of(&root).nodes[0];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 1,
                count: 1
            }]
        );
    }

    #[test]
    fn the_workspaces_own_crate_that_lists_another_crate_with_a_path_makes_the_workspaces_node_depend_on_it()
     {
        let root = StubDirectory::new("repo")
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[workspace]\nmembers = []\n\n[package]\nname = \"shop\"\n\n[dependencies]\nbilling = { path = \"../billing\" }\n",
            ))
            .with_directory(
                StubDirectory::new("billing")
                    .with_file("Cargo.toml", "[package]\nname = \"billing\"\n"),
            );

        let shop = &graph_of(&root).nodes[0];

        assert_eq!(
            shop.dependencies,
            vec![Dependency {
                target: 1,
                count: 1
            }]
        );
    }

    #[test]
    fn a_crate_that_lists_a_path_to_the_workspaces_own_crate_depends_on_the_workspaces_node() {
        let root = StubDirectory::new("repo")
            .with_directory(StubDirectory::new("shop").with_file(
                "Cargo.toml",
                "[workspace]\nmembers = []\n\n[package]\nname = \"shop\"\n",
            ))
            .with_directory(StubDirectory::new("tools").with_file(
                "Cargo.toml",
                "[package]\nname = \"tools\"\n\n[dependencies]\nshop = { path = \"../shop\" }\n",
            ));

        let tools = &graph_of(&root).nodes[1];

        assert_eq!(
            tools.dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }
}
