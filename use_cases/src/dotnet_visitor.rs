use std::io;

use crate::graph_builder::GraphBuilder;
use crate::visitor::{follow, visit_contents};
use crate::{Directory, File, Graph, Visitor};

/// MSBuild projects: C#, F#, Visual Basic, and C++, managed or native.
const PROJECT_EXTENSIONS: [&str; 4] = ["csproj", "fsproj", "vbproj", "vcxproj"];

/// A project is a node named after its file; a solution gathers the projects
/// it lists into one node named after its file. A project in two solutions
/// belongs to the first one found.
#[derive(Default)]
pub struct DotNetVisitor {
    builder: GraphBuilder,
    folder_path: Vec<String>,
    projects: Vec<Project>,
    solutions: Vec<Solution>,
}

/// Projects are known by their path, see `path_key`.
struct Project {
    path: String,
    name: String,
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
        for solution in std::mem::take(&mut self.solutions) {
            self.add_solution_node(solution);
        }
        for project in std::mem::take(&mut self.projects) {
            self.add_project_node(project);
        }
        self.builder.graph()
    }
}

impl DotNetVisitor {
    fn add_project(&mut self, file_name: &str, name: String, references: Vec<String>) {
        let project = Project {
            path: path_key(&self.folder_path, file_name).unwrap_or_default(),
            name,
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

    fn add_solution_node(&mut self, solution: Solution) {
        let node = self.builder.add_node(solution.name);
        for project in solution.projects {
            self.builder.lead(project, node);
        }
    }

    fn add_project_node(&mut self, project: Project) {
        let node = match self.builder.node_of(&project.path) {
            Some(solution) => solution,
            None => self.builder.add_node(project.name),
        };
        self.builder.lead(project.path, node);
        for reference in project.references {
            self.builder.refer(node, reference);
        }
    }

    fn folder_name(&self) -> String {
        self.folder_path.last().cloned().unwrap_or_default()
    }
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
    use crate::Dependency;
    use crate::test_tree::{StubDirectory, names_of};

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
    fn a_solution_gathers_its_projects_including_managed_cpp_into_one_node() {
        let graph = graph_of(&shop_with_solution("Shop.sln", SOLUTION));

        assert_eq!(names_of(&graph), vec!["Shop", "Tools"]);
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

        assert_eq!(
            graph.nodes[1].dependencies,
            vec![Dependency {
                target: 0,
                count: 1
            }]
        );
    }

    #[test]
    fn project_references_between_projects_depend_on_each_other() {
        let root = StubDirectory::new("repo")
            .with_directory(StubDirectory::new("Web").with_file(
                "Web.csproj",
                &project(&["../Core/Core.csproj", "../Gone/Gone.csproj"]),
            ))
            .with_directory(StubDirectory::new("Core").with_file("Core.csproj", &project(&[])));

        let graph = graph_of(&root);

        assert_eq!(
            graph.nodes[0].dependencies,
            vec![Dependency {
                target: 1,
                count: 1
            }]
        );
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
}
