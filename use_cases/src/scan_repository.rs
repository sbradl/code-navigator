use std::time::{Duration, Instant};

use crate::dotnet_visitor::DotNetVisitor;
use crate::rust_visitor::RustVisitor;
use crate::typescript_visitor::TypeScriptVisitor;
use crate::visitor::Visitor;
use crate::visitor::walk;
use crate::{Directory, Graph};

pub struct ScanRepositoryUseCase;

/// How long each step of a scan took, to find out why one is slow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScanReport {
    pub steps: Vec<(String, Duration)>,
}

impl ScanRepositoryUseCase {
    /// The nodes of every supported language, side by side, from one walk over
    /// the repository; then one error node per folder it could not read.
    pub fn handle(&self, folder: &dyn Directory) -> (Graph, ScanReport) {
        let mut report = ScanReport::default();
        let mut languages = languages();
        let unreadable = report.time("walking the folders", || {
            walk(folder, &mut visitors_of(&mut languages))
        });
        let graphs: Vec<Graph> = languages
            .into_iter()
            .map(|(name, visitor)| graph_of(visitor, name, &mut report))
            .collect();
        let mut graph = Graph::merged(graphs);
        for folder in unreadable {
            graph.add_error_node(folder.name, folder.error.to_string());
        }
        (graph, report)
    }
}

/// Every supported language with its name in the report, in the order its
/// nodes appear.
fn languages() -> Vec<(&'static str, Box<dyn Visitor>)> {
    vec![
        ("Rust", Box::new(RustVisitor::default())),
        (".NET", Box::new(DotNetVisitor::default())),
        ("TypeScript", Box::new(TypeScriptVisitor::default())),
    ]
}

fn visitors_of<'a>(languages: &'a mut [(&str, Box<dyn Visitor>)]) -> Vec<&'a mut dyn Visitor> {
    languages
        .iter_mut()
        // the cast shortens each boxed visitor's `'static` bound to `'a`
        .map(|(_, visitor)| visitor.as_mut() as &mut dyn Visitor)
        .collect()
}

impl ScanReport {
    /// One line per step, like `.NET, reading and parsing code: 12.3 s`.
    pub fn summary(&self) -> String {
        let lines: Vec<String> = self
            .steps
            .iter()
            .map(|(step, took)| format!("{step}: {:.1} s", took.as_secs_f32()))
            .collect();
        lines.join("\n")
    }

    fn time<T>(&mut self, step: &str, run: impl FnOnce() -> T) -> T {
        let started = Instant::now();
        let result = run();
        self.steps.push((step.to_string(), started.elapsed()));
        result
    }
}

/// Building the graph reads and parses the code.
fn graph_of(visitor: Box<dyn Visitor>, language: &str, report: &mut ScanReport) -> Graph {
    report.time(&format!("{language}, reading and parsing code"), || {
        visitor.graph()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_tree::{StubDirectory, names_of};

    fn node_names((graph, _): (Graph, ScanReport)) -> Vec<String> {
        names_of(&graph).into_iter().map(str::to_string).collect()
    }

    #[test]
    fn handle_of_a_folder_with_a_single_crate_shows_that_crate() {
        let folder =
            StubDirectory::new("my-repo").with_file("Cargo.toml", "[package]\nname = \"shop\"\n");
        let use_case = ScanRepositoryUseCase;

        assert_eq!(node_names(use_case.handle(&folder)), vec!["shop"]);
    }

    #[test]
    fn handle_of_a_folder_with_several_languages_shows_the_nodes_of_each() {
        let folder = StubDirectory::new("my-repo")
            .with_directory(
                StubDirectory::new("tools")
                    .with_file("Cargo.toml", "[package]\nname = \"tools\"\n"),
            )
            .with_directory(StubDirectory::new("Api").with_file("Api.csproj", "<Project />"))
            .with_directory(
                StubDirectory::new("web").with_file("package.json", "{\"name\": \"web\"}"),
            )
            .with_directory(StubDirectory::unreadable("secret"));
        let use_case = ScanRepositoryUseCase;

        assert_eq!(
            node_names(use_case.handle(&folder)),
            vec!["tools", "Api", "web", "secret"]
        );
    }

    #[test]
    fn handle_of_an_unreadable_folder_shows_it_as_one_error_node() {
        let folder = StubDirectory::new("my-repo")
            .with_file("Cargo.toml", "[workspace]\nmembers = [\"shop\"]\n")
            .with_directory(StubDirectory::unreadable("secret"))
            .with_directory(
                StubDirectory::new("shop").with_file("Cargo.toml", "[package]\nname = \"shop\"\n"),
            );

        let (graph, _) = ScanRepositoryUseCase.handle(&folder);

        let errors: Vec<(&str, Option<&str>)> = graph
            .nodes
            .iter()
            .filter(|node| node.error.is_some())
            .map(|node| (node.name.as_str(), node.error.as_deref()))
            .collect();
        assert_eq!(errors, vec![("secret", Some("permission denied"))]);
        assert_eq!(names_of(&graph), vec!["my-repo", "secret"]);
    }

    #[test]
    fn the_report_names_the_walk_and_every_language() {
        let folder = StubDirectory::new("my-repo");

        let (_, report) = ScanRepositoryUseCase.handle(&folder);

        assert_eq!(report.steps.len(), 4);
        assert!(
            report
                .summary()
                .starts_with("walking the folders: 0.0 s\nRust, reading and parsing code: ")
        );
    }
}
