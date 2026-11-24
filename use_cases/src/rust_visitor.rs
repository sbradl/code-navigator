use std::io;

use crate::{Directory, File, Node, Visitor};

#[derive(Default)]
pub struct RustVisitor {
    top_level_nodes: Vec<Node>,
    folder_path: Vec<String>,
    workspace_depth: usize,
    workspace_members: Vec<String>,
}

impl RustVisitor {
    pub fn top_level_nodes(self) -> Vec<Node> {
        self.top_level_nodes
    }
}

impl Visitor for RustVisitor {
    fn visit_directory(&mut self, directory: &dyn Directory) -> io::Result<()> {
        self.folder_path.push(directory.name());
        let result = self.visit_contents(directory);
        self.folder_path.pop();
        if self.folder_path.len() < self.workspace_depth {
            self.leave_workspace();
        }
        result
    }

    fn visit_file(&mut self, file: &dyn File) -> io::Result<()> {
        let manifest = parse_manifest(&file.content()?)?;
        if manifest.contains_key("workspace") {
            self.enter_workspace(&manifest);
        } else if !self.is_workspace_member() {
            self.top_level_nodes.push(Node {
                name: package_name(&manifest),
            });
        }
        Ok(())
    }
}

impl RustVisitor {
    fn visit_contents(&mut self, directory: &dyn Directory) -> io::Result<()> {
        if let Some(manifest) = manifest_of(directory)? {
            self.visit_file(manifest.as_ref())?;
        }
        self.visit_subdirectories(directory)
    }

    fn visit_subdirectories(&mut self, directory: &dyn Directory) -> io::Result<()> {
        for subdirectory in directory.directories()? {
            self.visit_directory(subdirectory.as_ref())?;
        }
        Ok(())
    }

    fn enter_workspace(&mut self, manifest: &toml::Table) {
        self.top_level_nodes.push(Node {
            name: self.folder_name(),
        });
        self.workspace_depth = self.folder_path.len();
        self.workspace_members = workspace_members(manifest);
    }

    fn leave_workspace(&mut self) {
        self.workspace_depth = 0;
        self.workspace_members.clear();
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

    #[derive(Clone)]
    struct StubDirectory {
        name: String,
        directories: Vec<StubDirectory>,
        files: Vec<StubFile>,
    }

    impl StubDirectory {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                directories: Vec::new(),
                files: Vec::new(),
            }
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
            Ok(self
                .directories
                .iter()
                .map(|directory| Box::new(directory.clone()) as Box<dyn Directory>)
                .collect())
        }

        fn files(&self) -> io::Result<Vec<Box<dyn File>>> {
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
        let mut visitor = RustVisitor::default();
        visitor.visit_directory(root).unwrap();
        visitor.top_level_nodes()
    }

    fn node(name: &str) -> Node {
        Node {
            name: name.to_string(),
        }
    }

    #[test]
    fn a_single_crate_is_a_top_level_node_named_after_its_package() {
        let root =
            StubDirectory::new("my-repo").with_file("Cargo.toml", "[package]\nname = \"shop\"\n");

        assert_eq!(top_level_nodes_of(&root), vec![node("shop")]);
    }

    #[test]
    fn a_workspace_is_a_top_level_node_named_after_its_folder() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
            .with_directory(
                StubDirectory::new("api")
                    .with_file("Cargo.toml", "[package]\nname = \"shop-api\"\n"),
            );

        assert_eq!(top_level_nodes_of(&root), vec![node("shop")]);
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
            vec![node("tools-cli"), node("tools-lib")]
        );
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
            vec![node("shop"), node("shop-tools")]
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

        assert_eq!(top_level_nodes_of(&root), vec![node("shop")]);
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
            vec![node("backend"), node("tools-api")]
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
            vec![node("shop"), node("shop-deep")]
        );
    }
}
