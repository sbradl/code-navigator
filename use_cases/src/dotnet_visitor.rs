use std::collections::HashMap;
use std::io;

use crate::graph_builder::GraphBuilder;
use crate::source_code::Language;
use crate::source_tree::{Owner, SourceFile, add_source_trees, relative};
use crate::visitor::{follow, visit_contents};
use crate::{Directory, File, Graph, Visitor};

/// MSBuild projects: C#, F#, Visual Basic, and C++, managed or native.
const PROJECT_EXTENSIONS: [&str; 4] = ["csproj", "fsproj", "vbproj", "vcxproj"];

/// A project is a node named after its file; a solution is a node named after
/// its file, with the projects it lists as children. A project in two solutions
/// belongs to the first one found. Beneath a project sit its folders, its C# and
/// C++ files, and their classes and methods.
#[derive(Default)]
pub struct DotNetVisitor {
    builder: GraphBuilder,
    folder_path: Vec<String>,
    projects: Vec<Project>,
    solutions: Vec<Solution>,
    source_files: Vec<SourceFile>,
}

/// Projects are known by their path, see `path_key`.
struct Project {
    path: String,
    name: String,
    folder: Vec<String>,
    references: Vec<String>,
}

struct Solution {
    name: String,
    projects: Vec<String>,
}

impl Visitor for DotNetVisitor {
    fn visit_directory(&mut self, directory: &dyn Directory) {
        self.folder_path.push(directory.name());
        if let Err(error) = visit_contents(self, directory) {
            self.builder.add_error_node(self.folder_name(), error);
        }
        self.folder_path.pop();
    }

    fn visit_file(&mut self, file: &dyn File) {
        let file_name = file.name();
        let (name, extension) = split_extension(&file_name);
        let is_project = PROJECT_EXTENSIONS.contains(&extension.as_str());
        if is_source(&file_name) {
            return self.add_source_file(file);
        }
        if !is_project && extension != "sln" && extension != "slnx" {
            return;
        }
        match file
            .content()
            .and_then(|content| listed_paths(&content, &extension))
        {
            Ok(paths) if is_project => self.add_project(&file_name, name, paths),
            Ok(paths) => self.add_solution(name, paths),
            Err(error) => self.builder.add_error_node(file_name, error),
        }
    }

    fn graph(mut self) -> Graph {
        let solution_of = self.add_solution_nodes();
        let projects = std::mem::take(&mut self.projects);
        let references = referenced_projects(&projects);
        let owners: Vec<Owner> = projects
            .into_iter()
            .zip(references)
            .map(|(project, references)| self.add_project_node(project, references, &solution_of))
            .collect();
        add_source_trees(
            &mut self.builder,
            &owners,
            std::mem::take(&mut self.source_files),
        );
        self.builder.graph()
    }
}

impl DotNetVisitor {
    fn add_project(&mut self, file_name: &str, name: String, references: Vec<String>) {
        let project = Project {
            path: path_key(&self.folder_path, file_name).unwrap_or_default(),
            name,
            folder: self.folder_path.clone(),
            references: self.path_keys(references),
        };
        self.projects.push(project);
    }

    fn add_solution(&mut self, name: String, projects: Vec<String>) {
        let projects = self.path_keys(projects);
        self.solutions.push(Solution { name, projects });
    }

    /// Paths that climb out of the repository are left out.
    fn path_keys(&self, paths: Vec<String>) -> Vec<String> {
        paths
            .iter()
            .filter_map(|path| path_key(&self.folder_path, path))
            .collect()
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

    /// The solution node of each project path the solutions list; the first solution wins.
    fn add_solution_nodes(&mut self) -> HashMap<String, usize> {
        let mut solution_of = HashMap::new();
        for solution in std::mem::take(&mut self.solutions) {
            let node = self.builder.add_node(solution.name);
            for project in solution.projects {
                solution_of.entry(project).or_insert(node);
            }
        }
        solution_of
    }

    fn add_project_node(
        &mut self,
        project: Project,
        references: Vec<usize>,
        solution_of: &HashMap<String, usize>,
    ) -> Owner {
        let node = match solution_of.get(&project.path) {
            Some(solution) => self.builder.add_child(*solution, project.name),
            None => self.builder.add_node(project.name),
        };
        self.builder.set_folder(node, relative(&project.folder));
        self.builder.lead(project.path, node);
        for reference in project.references {
            self.builder.refer(node, reference);
        }
        Owner {
            node,
            folder: project.folder,
            references,
        }
    }

    fn folder_name(&self) -> String {
        self.folder_path.last().cloned().unwrap_or_default()
    }
}

/// Per project, the projects of the repository it references, as indexes into `projects`.
fn referenced_projects(projects: &[Project]) -> Vec<Vec<usize>> {
    let index: HashMap<&str, usize> = projects
        .iter()
        .enumerate()
        .map(|(index, project)| (project.path.as_str(), index))
        .collect();
    projects
        .iter()
        .map(|project| {
            let references = project.references.iter();
            references
                .filter_map(|path| index.get(path.as_str()).copied())
                .collect()
        })
        .collect()
}

/// C# and C++ code, managed or native; F# and Visual Basic files are not read yet.
fn is_source(file_name: &str) -> bool {
    Language::of(file_name).is_some() && !Language::is_typescript(file_name)
}

/// The projects a project references, or a solution lists.
fn listed_paths(content: &str, extension: &str) -> io::Result<Vec<String>> {
    match extension {
        "sln" => Ok(solution_paths(content)),
        "slnx" => xml_paths(content, "Project", "Path"),
        _ => xml_paths(content, "ProjectReference", "Include"),
    }
}

/// Windows compares paths without case, and MSBuild runs mostly there.
fn path_key(folder: &[String], path: &str) -> Option<String> {
    Some(follow(folder, path)?.join("/").to_lowercase())
}

/// The file name without its extension, and the extension in lowercase.
fn split_extension(file_name: &str) -> (String, String) {
    match file_name.rsplit_once('.') {
        Some((stem, extension)) => (stem.to_string(), extension.to_lowercase()),
        None => (file_name.to_string(), String::new()),
    }
}

/// Lines like `Project("{type}") = "Billing", "src\Billing\Billing.csproj", "{id}"`;
/// solution folders, which are no projects, are left out.
fn solution_paths(content: &str) -> Vec<String> {
    content
        .lines()
        .filter(|line| line.starts_with("Project("))
        .filter_map(|line| line.split('"').nth(5))
        .filter(|path| PROJECT_EXTENSIONS.contains(&split_extension(path).1.as_str()))
        .map(str::to_string)
        .collect()
}

/// The `attribute` of every `element`, whatever XML namespace the file uses.
fn xml_paths(content: &str, element: &str, attribute: &str) -> io::Result<Vec<String>> {
    let document = roxmltree::Document::parse(content.trim_start_matches('\u{feff}'))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(document
        .descendants()
        .filter(|node| node.tag_name().name() == element)
        .filter_map(|node| node.attribute(attribute))
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_tree::{StubDirectory, names_beneath, names_of, top_level_dependencies};

    fn graph_of(root: &StubDirectory) -> Graph {
        let mut visitor = DotNetVisitor::default();
        visitor.visit_directory(root);
        visitor.graph()
    }

    fn project(references: &[&str]) -> String {
        let references: String = references
            .iter()
            .map(|path| format!("<ProjectReference Include=\"{path}\" />"))
            .collect();
        format!("<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup>{references}</ItemGroup></Project>")
    }

    const SOLUTION: &str = "\u{feff}
Microsoft Visual Studio Solution File, Format Version 12.00
Project(\"{2150E333-8FDC-42A3-9474-1A3956D46DE8}\") = \"src\", \"src\", \"{11111111-0000-0000-0000-000000000000}\"
EndProject
Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"Billing\", \"src\\Billing\\Billing.csproj\", \"{22222222-0000-0000-0000-000000000000}\"
EndProject
Project(\"{8BC9CEB8-8B4A-11D0-8D11-00A0C91BC942}\") = \"Interop\", \"src\\Interop\\Interop.vcxproj\", \"{33333333-0000-0000-0000-000000000000}\"
EndProject
";

    fn shop_with_solution(solution_file: &str, solution: &str) -> StubDirectory {
        StubDirectory::new("shop")
            .with_file(solution_file, solution)
            .with_directory(
                StubDirectory::new("src")
                    .with_directory(
                        StubDirectory::new("Billing").with_file("Billing.csproj", &project(&[])),
                    )
                    .with_directory(StubDirectory::new("Interop").with_file(
                        "Interop.vcxproj",
                        "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Project xmlns=\"http://schemas.microsoft.com/developer/msbuild/2003\"><PropertyGroup><CLRSupport>true</CLRSupport></PropertyGroup></Project>",
                    )),
            )
            .with_directory(StubDirectory::new("tools").with_file(
                "Tools.fsproj",
                &project(&["..\\src\\billing\\Billing.csproj"]),
            ))
    }

    #[test]
    fn a_project_without_a_solution_is_a_node_named_after_its_file() {
        let root = StubDirectory::new("repo").with_file("Shop.csproj", &project(&[]));

        assert_eq!(names_of(&graph_of(&root)), vec!["Shop"]);
    }

    #[test]
    fn a_solution_has_the_projects_it_lists_including_managed_cpp_as_children() {
        let graph = graph_of(&shop_with_solution("Shop.sln", SOLUTION));

        assert_eq!(names_of(&graph), vec!["Shop", "Tools"]);
        assert_eq!(names_beneath(&graph, Some(0)), vec!["Billing", "Interop"]);
    }

    #[test]
    fn an_xml_solution_gathers_its_projects_into_one_node() {
        let solution = "<Solution><Folder Name=\"/src/\"><Project Path=\"src/Billing/Billing.csproj\" /><Project Path=\"src/Interop/Interop.vcxproj\" /></Folder></Solution>";

        let graph = graph_of(&shop_with_solution("Shop.slnx", solution));

        assert_eq!(names_of(&graph), vec!["Shop", "Tools"]);
    }

    #[test]
    fn a_project_reference_into_a_solution_depends_on_the_solution_ignoring_case() {
        let graph = graph_of(&shop_with_solution("Shop.sln", SOLUTION));

        assert_eq!(top_level_dependencies(&graph), vec![(1, 0, 1)]);
    }

    #[test]
    fn project_references_between_projects_depend_on_each_other() {
        let root = StubDirectory::new("repo")
            .with_directory(StubDirectory::new("Web").with_file(
                "Web.csproj",
                &project(&["../Core/Core.csproj", "../Gone/Gone.csproj"]),
            ))
            .with_directory(StubDirectory::new("Core").with_file("Core.csproj", &project(&[])));

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![(0, 1, 1)]);
    }

    #[test]
    fn a_broken_project_is_an_error_node_named_after_its_file() {
        let root = StubDirectory::new("repo").with_file("Shop.csproj", "<Project>");

        let graph = graph_of(&root);

        assert_eq!(names_of(&graph), vec!["Shop.csproj"]);
        assert!(graph.nodes[0].error.is_some());
    }

    #[test]
    fn an_unreadable_folder_is_an_error_node() {
        let root = StubDirectory::new("repo").with_directory(StubDirectory::unreadable("secret"));

        assert!(graph_of(&root).nodes[0].error.is_some());
    }

    fn shop_with_code() -> StubDirectory {
        StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("Shop")
                    .with_file("Shop.csproj", &project(&["../Billing/Billing.csproj"]))
                    .with_directory(StubDirectory::new("Carts").with_file(
                        "Cart.cs",
                        "namespace Shop;\n\npublic class Cart\n{\n    public void Checkout(Invoice invoice)\n    {\n        Charge(invoice);\n    }\n}\n",
                    )),
            )
            .with_directory(
                StubDirectory::new("Billing")
                    .with_file("Billing.csproj", &project(&[]))
                    .with_file(
                        "Invoice.cs",
                        "public class Invoice\n{\n    public static void Charge(Invoice invoice) { }\n}\n",
                    ),
            )
    }

    #[test]
    fn beneath_a_project_sit_its_folders_files_classes_and_methods_with_their_source_locations() {
        let graph = graph_of(&shop_with_code());
        let shop = graph.node_named(&["Shop".to_string()]);

        assert_eq!(names_beneath(&graph, shop), vec!["Carts"]);
        let checkout = graph
            .node_named(&["Shop", "Carts", "Cart.cs", "Cart", "Checkout"].map(String::from))
            .unwrap();
        assert_eq!(
            graph.nodes[checkout].location,
            Some(crate::SourceLocation {
                file: "Shop/Carts/Cart.cs".to_string(),
                line: 5,
                last_line: 8
            })
        );
    }

    #[test]
    fn code_using_a_class_and_calling_a_method_of_another_project_adds_to_the_projects_dependency()
    {
        let graph = graph_of(&shop_with_code());

        // the project reference, the use of Invoice, and the call of Charge
        assert_eq!(top_level_dependencies(&graph), vec![(0, 1, 3)]);
    }

    #[test]
    fn a_class_of_a_project_that_is_not_referenced_gives_no_dependency() {
        let root = StubDirectory::new("repo")
            .with_directory(
                StubDirectory::new("Shop")
                    .with_file("Shop.csproj", &project(&[]))
                    .with_file("Cart.cs", "public class Cart { Invoice invoice; }\n"),
            )
            .with_directory(
                StubDirectory::new("Billing")
                    .with_file("Billing.csproj", &project(&[]))
                    .with_file("Invoice.cs", "public class Invoice { }\n"),
            );

        assert_eq!(top_level_dependencies(&graph_of(&root)), vec![]);
    }

    #[test]
    fn a_member_access_does_not_use_a_class_of_the_same_name() {
        let root = StubDirectory::new("Shop")
            .with_file("Shop.csproj", &project(&[]))
            .with_file("Status.cs", "public enum Status { Open }\n")
            .with_file(
                "Cart.cs",
                "public class Cart { int Count() { return order.Status; } }\n",
            );

        let graph = graph_of(&root);
        let files = graph.children_of(Some(0));

        assert_eq!(graph.dependencies_between(&files), vec![]);
    }
}
