use std::collections::HashMap;
use std::io;
use std::sync::Arc;

use crate::graph_builder::GraphBuilder;
use crate::source_code::Language;
use crate::source_tree::{Owner, SourceFile, add_source_trees, relative};
use crate::visitor::{folder_name, follow, split_extension};
use crate::{File, Graph, NodeId, Visitor};

/// Dependencies a Cargo.toml lists with a `path`.
const PATH_IN_CARGO_TOML: &str = "path in Cargo.toml";

/// A crate is a node named after its package; a workspace is a node named
/// after its folder, with its members as children, and is the node of its own
/// crate too. A crate depends on the crates it lists with a `path`. Beneath a
/// crate sit its folders, its .rs files, and their types, functions and methods.
#[derive(Default)]
pub struct RustVisitor {
    builder: GraphBuilder,
    crates: Vec<Crate>,
    source_files: Vec<SourceFile>,
    workspace: Option<Workspace>,
}

/// A crate's folder and the folders of the crates it lists with a `path`,
/// directly or through `workspace = true`.
struct Crate {
    node: NodeId,
    folder: Vec<String>,
    dependencies: Vec<Vec<String>>,
}

/// The workspace the walk is inside of.
struct Workspace {
    folder: Vec<String>,
    node: NodeId,
    members: Vec<String>,
    /// The paths in `[workspace.dependencies]`, by crate name.
    paths: HashMap<String, Vec<String>>,
}

/// The parser for a file of Rust code; other files are not code.
fn source_language(file_name: &str) -> Option<Language> {
    match split_extension(file_name).1.as_str() {
        "rs" => Some(Language::rust()),
        _ => None,
    }
}

impl Visitor for RustVisitor {
    fn visit_file(&mut self, folder_path: &[String], file: Arc<dyn File>) {
        if let Some(language) = source_language(&file.name()) {
            let folder = folder_path.to_vec();
            return self.source_files.push(SourceFile {
                folder,
                file,
                language,
            });
        }
        if file.name() != "Cargo.toml" {
            return;
        }
        match file.content().and_then(|content| parse_manifest(&content)) {
            Ok(manifest) => self.visit_manifest(folder_path, &manifest),
            Err(error) => self.add_error_node(folder_path, &error),
        }
    }

    fn leave_directory(&mut self, folder_path: &[String]) {
        if self
            .workspace
            .as_ref()
            .is_some_and(|workspace| workspace.folder == folder_path)
        {
            self.workspace = None;
        }
    }

    fn visit_unreadable_directory(&mut self, folder_path: &[String], error: &io::Error) {
        self.add_error_node(folder_path, error);
    }

    fn graph(mut self) -> Graph {
        let crates = std::mem::take(&mut self.crates);
        let references = referenced_crates(&crates);
        let owners: Vec<Owner> = crates
            .into_iter()
            .zip(references)
            .map(|(each, references)| Owner {
                node: each.node,
                folder: each.folder,
                references,
            })
            .collect();
        add_source_trees(
            &mut self.builder,
            &owners,
            std::mem::take(&mut self.source_files),
        );
        self.builder.graph()
    }
}

impl RustVisitor {
    fn visit_manifest(&mut self, folder_path: &[String], manifest: &toml::Table) {
        if manifest.contains_key("workspace") {
            return self.enter_workspace(folder_path, manifest);
        }
        let name = package_name(manifest);
        let node = match self.workspace_holding(folder_path) {
            Some(workspace) => self.builder.add_child(workspace, name),
            None => self.builder.add_node(name),
        };
        self.add_crate(folder_path, manifest, node);
    }

    fn enter_workspace(&mut self, folder_path: &[String], manifest: &toml::Table) {
        let node = self.builder.add_node(folder_name(folder_path));
        self.builder.set_folder(node, relative(folder_path));
        self.workspace = Some(Workspace {
            folder: folder_path.to_vec(),
            node,
            members: workspace_members(manifest),
            paths: workspace_paths_in(folder_path, manifest),
        });
        if manifest.contains_key("package") {
            self.add_crate(folder_path, manifest, node);
        }
    }

    /// The crate in the folder `folder_path` leads to is the code of `node`.
    fn add_crate(&mut self, folder_path: &[String], manifest: &toml::Table, node: NodeId) {
        self.builder.set_folder(node, relative(folder_path));
        self.builder.lead(folder_path.join("/"), node);
        let dependencies: Vec<Vec<String>> = dependencies(manifest)
            .filter_map(|(name, specification)| {
                self.target_folder(folder_path, name, specification)
            })
            .collect();
        for folder in &dependencies {
            self.builder
                .refer_because(node, folder.join("/"), PATH_IN_CARGO_TOML);
        }
        let folder = folder_path.to_vec();
        self.crates.push(Crate {
            node,
            folder,
            dependencies,
        });
    }

    fn target_folder(
        &self,
        folder_path: &[String],
        name: &str,
        specification: &toml::Value,
    ) -> Option<Vec<String>> {
        match path_of(specification) {
            Some(path) => follow(folder_path, path),
            None if is_inherited(specification) => {
                self.workspace.as_ref()?.paths.get(name).cloned()
            }
            None => None,
        }
    }

    /// Inside a workspace, an error is one of its children.
    fn add_error_node(&mut self, folder_path: &[String], error: &io::Error) {
        let name = folder_name(folder_path);
        match &self.workspace {
            Some(workspace) => self.builder.add_error_child(workspace.node, name, error),
            None => self.builder.add_error_node(name, error),
        }
    }

    /// The node of the workspace the crate in `folder_path` is a member of.
    fn workspace_holding(&self, folder_path: &[String]) -> Option<NodeId> {
        let workspace = self.workspace.as_ref()?;
        let path_in_workspace = folder_path[workspace.folder.len()..].join("/");
        let is_member = workspace
            .members
            .iter()
            .any(|member| matches_member(member, &path_in_workspace));
        is_member.then_some(workspace.node)
    }
}

/// Per crate, the crates of the repository it lists, as indexes into `crates`.
fn referenced_crates(crates: &[Crate]) -> Vec<Vec<usize>> {
    let index: HashMap<&[String], usize> = crates
        .iter()
        .enumerate()
        .map(|(index, each)| (each.folder.as_slice(), index))
        .collect();
    crates
        .iter()
        .map(|each| {
            let folders = each.dependencies.iter();
            folders
                .filter_map(|folder| index.get(folder.as_slice()).copied())
                .collect()
        })
        .collect()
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

/// The paths in `[workspace.dependencies]` lead from the workspace's own folder.
fn workspace_paths_in(
    folder_path: &[String],
    manifest: &toml::Table,
) -> HashMap<String, Vec<String>> {
    manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(|dependencies| dependencies.as_table())
        .into_iter()
        .flatten()
        .filter_map(|(name, specification)| {
            let folder = follow(folder_path, path_of(specification)?)?;
            Some((name.clone(), folder))
        })
        .collect()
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
    use crate::test_tree::{
        StubDirectory, counted, names_beneath, names_of, top_level_dependencies, walked_graph,
    };

    fn graph_of(root: &StubDirectory) -> Graph {
        walked_graph::<RustVisitor>(root)
    }

    fn package(folder: &str, name: &str) -> StubDirectory {
        StubDirectory::new(folder)
            .with_file("Cargo.toml", &format!("[package]\nname = \"{name}\"\n"))
    }

    /// A crate named `shop` that lists `section` with `dependency`.
    fn shop_listing(section: &str, dependency: &str) -> StubDirectory {
        StubDirectory::new("shop").with_file(
            "Cargo.toml",
            &format!("[package]\nname = \"shop\"\n\n[{section}]\n{dependency}\n"),
        )
    }

    /// Billing first, then shop listing billing with a path.
    fn shop_and_billing(section: &str, dependency: &str) -> StubDirectory {
        StubDirectory::new("my-repo")
            .with_directory(package("billing", "billing"))
            .with_directory(shop_listing(section, dependency))
    }

    const BILLING_BY_PATH: &str = "billing = { path = \"../billing\" }";

    #[test]
    fn a_single_crate_is_a_top_level_node_named_after_its_package() {
        let root = package("my-repo", "shop");

        assert_eq!(names_of(&graph_of(&root)), vec!["shop"]);
    }

    #[test]
    fn a_workspace_is_a_top_level_node_named_after_its_folder_with_its_members_as_children() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
            .with_directory(package("api", "shop-api"));

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["shop"]);
        assert_eq!(names_beneath(&graph, Some(NodeId(0))), vec!["shop-api"]);
    }

    #[test]
    fn crates_without_a_workspace_are_each_a_top_level_node() {
        let root = StubDirectory::new("tools")
            .with_file("README.md", "# Tools\n")
            .with_directory(package("cli", "tools-cli"))
            .with_directory(package("lib", "tools-lib"));

        assert_eq!(names_of(&graph_of(&root)), vec!["tools-cli", "tools-lib"]);
    }

    #[test]
    fn each_node_gets_its_own_id() {
        let root = StubDirectory::new("tools")
            .with_directory(package("cli", "tools-cli"))
            .with_directory(package("lib", "tools-lib"));

        let ids: Vec<NodeId> = graph_of(&root).nodes.iter().map(|node| node.id).collect();

        assert_eq!(ids, vec![NodeId(0), NodeId(1)]);
    }

    #[test]
    fn a_crate_that_is_no_member_of_the_workspace_is_a_top_level_node_of_its_own() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
            .with_directory(package("api", "shop-api"))
            .with_directory(package("tools", "shop-tools"));

        assert_eq!(names_of(&graph_of(&root)), vec!["shop", "shop-tools"]);
    }

    #[test]
    fn crates_matched_by_a_member_pattern_belong_to_the_workspace() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
            .with_directory(
                StubDirectory::new("crates")
                    .with_directory(package("api", "shop-api"))
                    .with_directory(package("web", "shop-web")),
            );

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["shop"]);
        assert_eq!(
            names_beneath(&graph, Some(NodeId(0))),
            vec!["shop-api", "shop-web"]
        );
    }

    #[test]
    fn a_crate_beside_a_workspace_folder_is_no_member_of_it() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("backend")
                    .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
                    .with_directory(package("api", "backend-api")),
            )
            .with_directory(
                StubDirectory::new("tools").with_directory(package("api", "tools-api")),
            );

        assert_eq!(names_of(&graph_of(&root)), vec!["backend", "tools-api"]);
    }

    #[test]
    fn a_member_pattern_matches_only_one_folder_level() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n")
            .with_directory(StubDirectory::new("crates").with_directory(
                StubDirectory::new("nested").with_directory(package("deep", "shop-deep")),
            ));

        assert_eq!(names_of(&graph_of(&root)), vec!["shop", "shop-deep"]);
    }

    #[test]
    fn a_path_dependency_names_cargo_toml_as_its_reason() {
        let root = shop_and_billing("dependencies", BILLING_BY_PATH);

        let shop = &graph_of(&root).nodes[1];

        assert_eq!(shop.dependencies[0].reasons, vec!["path in Cargo.toml"]);
    }

    #[test]
    fn a_node_knows_the_folder_of_its_crate_or_workspace() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("shop")
                    .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
                    .with_directory(package("api", "shop-api")),
            )
            .with_directory(package("tools", "tools"));

        let folders: Vec<_> = graph_of(&root)
            .nodes
            .into_iter()
            .map(|node| node.folder)
            .collect();

        assert_eq!(
            folders,
            vec![
                Some("shop".to_string()),
                Some("shop/api".to_string()),
                Some("tools".to_string())
            ]
        );
    }

    fn assert_error_node_then_shop(graph: &Graph, parent: Option<NodeId>) {
        assert_eq!(names_beneath(graph, parent), vec!["billing", "shop"]);
        let nodes: Vec<&crate::Node> = graph
            .children_of(parent)
            .into_iter()
            .map(|node| &graph.nodes[node])
            .collect();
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
            .with_directory(package("shop", "shop"));

        assert_error_node_then_shop(&graph_of(&root), None);
    }

    #[test]
    fn an_unreadable_folder_does_not_hide_the_others() {
        let root = StubDirectory::new("my-repo")
            .with_directory(StubDirectory::unreadable("billing"))
            .with_directory(package("shop", "shop"));

        assert_error_node_then_shop(&graph_of(&root), None);
    }

    #[test]
    fn an_unreadable_folder_inside_a_workspace_is_an_error_node_inside_it() {
        let root = StubDirectory::new("my-repo")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"shop\"]\n")
            .with_directory(StubDirectory::unreadable("billing"))
            .with_directory(package("shop", "shop"));

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["my-repo"]);
        assert_error_node_then_shop(&graph, Some(NodeId(0)));
    }

    #[test]
    fn a_broken_member_of_a_workspace_is_an_error_node_inside_it() {
        let root = StubDirectory::new("my-repo")
            .with_file(
                "Cargo.toml",
                "[workspace]\nmembers = [\"shop\", \"billing\"]\n",
            )
            .with_directory(StubDirectory::new("billing").with_file("Cargo.toml", "[package"))
            .with_directory(package("shop", "shop"));

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["my-repo"]);
        assert_error_node_then_shop(&graph, Some(NodeId(0)));
    }

    #[test]
    fn a_crate_that_lists_another_crate_with_a_path_depends_on_it_once() {
        let root = shop_and_billing("dependencies", BILLING_BY_PATH);

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(1, 0, 1)]
        );
    }

    #[test]
    fn a_crate_listed_under_any_dependencies_section_with_a_path_is_a_dependency() {
        for section in [
            "dev-dependencies",
            "build-dependencies",
            "target.'cfg(windows)'.dependencies",
            "target.'cfg(windows)'.dev-dependencies",
            "target.'cfg(windows)'.build-dependencies",
        ] {
            let root = shop_and_billing(section, BILLING_BY_PATH);

            assert_eq!(
                top_level_dependencies(&graph_of(&root)),
                vec![counted(1, 0, 1)],
                "{section}"
            );
        }
    }

    #[test]
    fn a_crate_that_lists_the_same_crate_in_two_sections_depends_on_it_with_a_count_of_two() {
        let root = shop_and_billing(
            "dependencies",
            &format!("{BILLING_BY_PATH}\n\n[dev-dependencies]\n{BILLING_BY_PATH}"),
        );

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(1, 0, 2)]
        );
    }

    #[test]
    fn a_path_that_leads_nowhere_gives_no_dependency() {
        let root = shop_and_billing("dependencies", "billing = { path = \"../gone\" }");

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![]);
    }

    #[test]
    fn a_path_that_leads_outside_the_repository_gives_no_dependency() {
        let root = shop_and_billing("dependencies", "billing = { path = \"../../billing\" }");

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![]);
    }

    #[test]
    fn a_path_to_a_broken_crate_gives_no_dependency() {
        let root = StubDirectory::new("my-repo")
            .with_directory(StubDirectory::new("billing").with_file("Cargo.toml", "[package"))
            .with_directory(shop_listing("dependencies", BILLING_BY_PATH));

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![]);
    }

    #[test]
    fn a_crate_depends_on_a_crate_that_the_scanner_finds_after_it() {
        let root = StubDirectory::new("my-repo")
            .with_directory(shop_listing("dependencies", BILLING_BY_PATH))
            .with_directory(package("billing", "billing"));

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(0, 1, 1)]
        );
    }

    #[test]
    fn a_crate_from_the_internet_gives_no_dependency() {
        let root = shop_and_billing("dependencies", "billing = \"1\"");

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![]);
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
            .with_directory(package("billing", "billing"));

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(0, 1, 2)]
        );
    }

    #[test]
    fn a_dependency_between_members_of_the_same_workspace_shows_inside_it() {
        let root = StubDirectory::new("shop")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\", \"web\"]\n")
            .with_directory(package("api", "shop-api"))
            .with_directory(StubDirectory::new("web").with_file(
                "Cargo.toml",
                "[package]\nname = \"shop-web\"\n\n[dependencies]\nshop-api = { path = \"../api\" }\n",
            ));

        let graph = graph_of(&root);

        assert_eq!(top_level_dependencies(&graph), vec![]);
        let members = graph.children_of(Some(NodeId(0)));
        assert_eq!(graph.dependencies_between(&members), vec![counted(1, 0, 1)]);
    }

    #[test]
    fn a_crate_that_lists_a_member_of_another_workspace_depends_on_that_workspaces_node() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("backend")
                    .with_file("Cargo.toml", "[workspace]\nmembers = [\"api\"]\n")
                    .with_directory(package("api", "backend-api")),
            )
            .with_directory(StubDirectory::new("tools").with_file(
                "Cargo.toml",
                "[package]\nname = \"tools\"\n\n[dependencies]\nbackend-api = { path = \"../backend/api\" }\n",
            ));

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(1, 0, 1)]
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
            .with_directory(package("billing", "billing"));

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(0, 1, 1)]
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
            .with_directory(package("billing", "billing"));

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(0, 1, 1)]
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

        assert_eq!(
            top_level_dependencies(&graph_of(&root)),
            vec![counted(1, 0, 1)]
        );
    }

    #[test]
    fn beneath_a_crate_sit_its_folders_rs_files_and_what_they_declare() {
        let root = package("shop", "shop").with_directory(
            StubDirectory::new("src")
                .with_file("cart.rs", "pub struct Cart;\n\npub fn checkout() {}\n"),
        );

        let graph = graph_of(&root);
        let cart = graph.node_named(&["shop", "src", "cart.rs"].map(String::from));

        assert_eq!(names_beneath(&graph, cart), vec!["Cart", "checkout"]);
    }

    #[test]
    fn a_function_calling_a_function_of_a_crate_listed_with_a_path_depends_on_it() {
        let root = StubDirectory::new("my-repo")
            .with_directory(
                package("billing", "billing").with_file("lib.rs", "pub fn charge() {}\n"),
            )
            .with_directory(
                shop_listing("dependencies", BILLING_BY_PATH)
                    .with_file("lib.rs", "pub fn sell() { billing::charge(); }\n"),
            );

        let graph = graph_of(&root);
        let sell = graph.node_named(&["shop", "lib.rs", "sell"].map(String::from));
        let charge = graph.node_named(&["billing", "lib.rs", "charge"].map(String::from));

        assert_eq!(
            graph.nodes[sell.unwrap()].dependencies[0].target,
            charge.unwrap()
        );
    }

    #[test]
    fn a_workspace_member_owns_the_code_in_its_folder() {
        let root = StubDirectory::new("shop")
            .with_file(
                "Cargo.toml",
                "[workspace]\nmembers = [\"api\"]\n\n[package]\nname = \"shop\"\n",
            )
            .with_file("main.rs", "fn main() {}\n")
            .with_directory(package("api", "shop-api").with_file("lib.rs", "pub fn serve() {}\n"));

        let graph = graph_of(&root);

        assert_eq!(
            names_beneath(&graph, Some(NodeId(0))),
            vec!["shop-api", "main.rs"]
        );
        assert_eq!(names_beneath(&graph, Some(NodeId(1))), vec!["lib.rs"]);
    }
}
