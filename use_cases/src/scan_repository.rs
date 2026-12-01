use std::time::{Duration, Instant};

use crate::cached_directory::CachedDirectory;
use crate::{Directory, DotNetVisitor, Graph, RustVisitor, TypeScriptVisitor, Visitor};

pub struct ScanRepositoryUseCase;

/// How long each step of a scan took, to find out why one is slow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScanReport {
    pub steps: Vec<(String, Duration)>,
}

impl ScanRepositoryUseCase {
    /// The nodes of every supported language, side by side. Every language walks the
    /// repository on its own; folders are listed only once, by the first.
    pub fn handle(&self, folder: &dyn Directory) -> (Graph, ScanReport) {
        let mut report = ScanReport::default();
        let folder = CachedDirectory::root(folder);
        let graphs = [
            graph_of(RustVisitor::default(), &folder, "Rust", &mut report),
            graph_of(DotNetVisitor::default(), &folder, ".NET", &mut report),
            graph_of(
                TypeScriptVisitor::default(),
                &folder,
                "TypeScript",
                &mut report,
            ),
        ];
        (Graph::merged(graphs), report)
    }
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
}

/// The first walk lists the folders; building the graph reads and parses the code.
fn graph_of(
    mut visitor: impl Visitor,
    folder: &dyn Directory,
    language: &str,
    report: &mut ScanReport,
) -> Graph {
    let started = Instant::now();
    visitor.visit_directory(folder);
    report.steps.push((
        format!("{language}, walking the folders"),
        started.elapsed(),
    ));
    let started = Instant::now();
    let graph = visitor.graph();
    report.steps.push((
        format!("{language}, reading and parsing code"),
        started.elapsed(),
    ));
    graph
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
            vec!["tools", "secret", "Api", "web"]
        );
    }

    #[test]
    fn the_report_names_every_step_of_every_language() {
        let folder = StubDirectory::new("my-repo");

        let (_, report) = ScanRepositoryUseCase.handle(&folder);

        assert_eq!(report.steps.len(), 6);
        assert!(
            report
                .summary()
                .starts_with("Rust, walking the folders: 0.0 s\n")
        );
    }
}
