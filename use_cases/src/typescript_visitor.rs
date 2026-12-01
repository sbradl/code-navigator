use std::io;

use serde_json::Value;

use crate::graph_builder::GraphBuilder;
use crate::source_code::Language;
use crate::source_tree::{Owner, SourceFile, add_source_trees, relative};
use crate::visitor::visit_contents;
use crate::{Directory, File, Graph, Visitor};

const DEPENDENCY_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];

/// TypeScript and JavaScript, Angular included: a package.json is a node named
/// after its package; one with `workspaces` has the packages they match as
/// children. A package depends on the packages it lists by name. Beneath a
/// package sit its folders, files, and their classes, functions and methods.
#[derive(Default)]
pub struct TypeScriptVisitor {
    builder: GraphBuilder,
    folder_path: Vec<String>,
    packages: Vec<Package>,
    source_files: Vec<SourceFile>,
}

struct Package {
    folder: Vec<String>,
    name: String,
    dependencies: Vec<String>,
    workspaces: Vec<glob::Pattern>,
}

impl Visitor for TypeScriptVisitor {
    fn visit_directory(&mut self, directory: &dyn Directory) {
        self.folder_path.push(directory.name());
        if let Err(error) = visit_contents(self, directory) {
            self.builder.add_error_node(self.folder_name(), error);
        }
        self.folder_path.pop();
    }

    fn visit_file(&mut self, file: &dyn File) {
        if Language::is_typescript(&file.name()) {
            return self.add_source_file(file);
        }
        if file.name() != "package.json" {
            return;
        }
        match file.content().and_then(|content| parse_json(&content)) {
            Ok(manifest) => self.add_package(&manifest),
            Err(error) => self.builder.add_error_node(self.folder_name(), error),
        }
    }

    fn graph(mut self) -> Graph {
        let packages = std::mem::take(&mut self.packages);
        let workspaces: Vec<(&Package, usize)> = packages
            .iter()
            .filter(|package| !package.workspaces.is_empty())
            .map(|package| (package, self.builder.add_node(package.name.clone())))
            .collect();
        let mut owners = Vec::new();
        for (package, references) in packages.iter().zip(referenced_packages(&packages)) {
            let node = match workspace_of(package, &workspaces) {
                Some(workspace) if package.workspaces.is_empty() => {
                    self.builder.add_child(workspace, package.name.clone())
                }
                Some(workspace) => workspace,
                None => self.builder.add_node(package.name.clone()),
            };
            self.builder.set_folder(node, relative(&package.folder));
            self.add_references(package, node);
            owners.push(Owner {
                node,
                folder: package.folder.clone(),
                references,
            });
        }
        add_source_trees(
            &mut self.builder,
            &owners,
            std::mem::take(&mut self.source_files),
        );
        self.builder.graph()
    }
}

impl TypeScriptVisitor {
    fn add_package(&mut self, manifest: &Value) {
        let package = Package {
            folder: self.folder_path.clone(),
            name: text(manifest.get("name")).unwrap_or_else(|| self.folder_name()),
            dependencies: dependencies(manifest),
            workspaces: workspace_patterns(manifest),
        };
        self.packages.push(package);
    }

    fn add_source_file(&mut self, file: &dyn File) {
        // shortcut: an unreadable source file is left out; show it as an error node when developers miss files
        if let Ok(content) = file.content() {
            let folder = self.folder_path.clone();
            self.source_files.push(SourceFile {
                folder,
                name: file.name(),
                content,
            });
        }
    }

    fn add_references(&mut self, package: &Package, node: usize) {
        self.builder.lead(package.name.clone(), node);
        for dependency in &package.dependencies {
            self.builder.refer(node, dependency.clone());
        }
    }

    fn folder_name(&self) -> String {
        self.folder_path.last().cloned().unwrap_or_default()
    }
}

/// Per package, the packages of the repository it lists, as indexes into `packages`.
fn referenced_packages(packages: &[Package]) -> Vec<Vec<usize>> {
    let mut index = std::collections::HashMap::new();
    for (position, package) in packages.iter().enumerate() {
        index.entry(package.name.as_str()).or_insert(position);
    }
    packages
        .iter()
        .map(|package| {
            let names = package.dependencies.iter();
            names
                .filter_map(|name| index.get(name.as_str()).copied())
                .collect()
        })
        .collect()
}

/// The node of the first workspace that is the package itself or matches it.
fn workspace_of(package: &Package, workspaces: &[(&Package, usize)]) -> Option<usize> {
    workspaces
        .iter()
        .find(|(workspace, _)| is_member(package, workspace))
        .map(|(_, node)| *node)
}

fn is_member(package: &Package, workspace: &Package) -> bool {
    let Some(path_in_workspace) = package.folder.strip_prefix(workspace.folder.as_slice()) else {
        return false;
    };
    let path_in_workspace = path_in_workspace.join("/");
    // like npm: `*` stays within one folder level, `**` crosses them
    let one_level = glob::MatchOptions {
        require_literal_separator: true,
        ..Default::default()
    };
    path_in_workspace.is_empty()
        || workspace
            .workspaces
            .iter()
            .any(|pattern| pattern.matches_with(&path_in_workspace, one_level))
}

fn dependencies(manifest: &Value) -> Vec<String> {
    DEPENDENCY_SECTIONS
        .iter()
        .filter_map(|section| manifest.get(section)?.as_object())
        .flat_map(|section| section.keys().cloned())
        .collect()
}

/// `"workspaces": ["packages/*"]`, or Yarn's `"workspaces": { "packages": [...] }`;
/// invalid patterns are left out.
fn workspace_patterns(manifest: &Value) -> Vec<glob::Pattern> {
    let workspaces = manifest.get("workspaces");
    let patterns = workspaces
        .and_then(|workspaces| workspaces.get("packages"))
        .or(workspaces)
        .and_then(Value::as_array);
    patterns
        .into_iter()
        .flatten()
        .filter_map(|pattern| glob::Pattern::new(pattern.as_str()?.trim_start_matches("./")).ok())
        .collect()
}

fn text(value: Option<&Value>) -> Option<String> {
    value?.as_str().map(str::to_string)
}

fn parse_json(content: &str) -> io::Result<Value> {
    serde_json::from_str(content).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_tree::{StubDirectory, names_beneath, names_of, top_level_dependencies};

    fn graph_of(root: &StubDirectory) -> Graph {
        let mut visitor = TypeScriptVisitor::default();
        visitor.visit_directory(root);
        visitor.graph()
    }

    fn package(folder: &str, name: &str, dependencies: &str) -> StubDirectory {
        StubDirectory::new(folder).with_file(
            "package.json",
            &format!("{{\"name\": \"{name}\", \"devDependencies\": {{{dependencies}}}}}"),
        )
    }

    #[test]
    fn a_package_is_a_node_named_after_its_package() {
        let root = package("repo", "@shop/web", "");

        assert_eq!(names_of(&graph_of(&root)), vec!["@shop/web"]);
    }

    #[test]
    fn a_package_without_a_name_is_named_after_its_folder() {
        let root = StubDirectory::new("frontend").with_file("package.json", "{}");

        assert_eq!(names_of(&graph_of(&root)), vec!["frontend"]);
    }

    #[test]
    fn installed_packages_are_left_out() {
        let root = package("repo", "web", "\"left-pad\": \"1\"").with_directory(
            StubDirectory::new("node_modules").with_directory(package("left-pad", "left-pad", "")),
        );

        assert_eq!(names_of(&graph_of(&root)), vec!["web"]);
    }

    #[test]
    fn a_package_depends_on_another_package_of_the_repository_it_lists() {
        let root = StubDirectory::new("repo")
            .with_directory(package(
                "web",
                "web",
                "\"ui\": \"workspace:*\", \"rxjs\": \"7\"",
            ))
            .with_directory(package("ui", "ui", ""));

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![(0, 1, 1)]);
    }

    #[test]
    fn a_workspace_has_the_packages_its_patterns_match_as_children() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("shop")
                    .with_file(
                        "package.json",
                        "{\"name\": \"shop\", \"workspaces\": {\"packages\": [\"./packages/*\"]}}",
                    )
                    .with_directory(
                        StubDirectory::new("packages")
                            .with_directory(package("ui", "@shop/ui", "\"billing\": \"1\""))
                            .with_directory(package("web", "@shop/web", "\"@shop/ui\": \"1\"")),
                    ),
            )
            .with_directory(package("billing", "billing", ""));

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["shop", "billing"]);
        assert_eq!(
            names_beneath(&graph, Some(0)),
            vec!["@shop/ui", "@shop/web"]
        );
        assert_eq!(top_level_dependencies(&graph), vec![(0, 1, 1)]);
    }

    #[test]
    fn a_broken_package_json_is_an_error_node_named_after_its_folder() {
        let root = StubDirectory::new("web").with_file("package.json", "{");

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["web"]);
        assert!(graph.nodes[0].error.is_some());
    }

    #[test]
    fn beneath_a_package_sit_its_folders_files_and_what_they_declare() {
        let root = package("web", "web", "").with_directory(
            StubDirectory::new("src")
                .with_file(
                    "cart.component.ts",
                    "export class CartComponent {\n  constructor(private billing: BillingService) {}\n  pay() { this.billing.charge(); }\n}\n",
                )
                .with_file(
                    "billing.service.ts",
                    "export class BillingService {\n  charge() {}\n}\n",
                ),
        );

        let graph = graph_of(&root);
        let src = graph.node_named(&["web", "src"].map(String::from));

        assert_eq!(
            names_beneath(&graph, src),
            vec!["cart.component.ts", "billing.service.ts"]
        );
        let files = graph.children_of(src);
        assert_eq!(graph.dependencies_between(&files), vec![(0, 1, 2)]);
    }
}
