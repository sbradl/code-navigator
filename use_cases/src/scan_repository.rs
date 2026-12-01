use std::rc::Rc;

use crate::{
    Directory, DotNetVisitor, Graph, GraphLayout, GraphViewModel, RustVisitor, TypeScriptVisitor,
    Visitor,
};

pub struct ScanRepositoryUseCase {
    layout: Rc<dyn GraphLayout>,
}

impl ScanRepositoryUseCase {
    pub fn new(layout: Rc<dyn GraphLayout>) -> Self {
        Self { layout }
    }

    pub fn handle(&self, folder: &dyn Directory) -> GraphViewModel {
        let graph = Graph::merged([
            graph_of(RustVisitor::default(), folder),
            graph_of(DotNetVisitor::default(), folder),
            graph_of(TypeScriptVisitor::default(), folder),
        ]);
        self.layout.layout(&graph)
    }
}

/// shortcut: every language walks the repository on its own; walk once when scans get too slow
fn graph_of(mut visitor: impl Visitor, folder: &dyn Directory) -> Graph {
    visitor.visit_directory(folder);
    visitor.graph()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RingLayout;
    use crate::test_tree::StubDirectory;

    fn node_names(view_model: GraphViewModel) -> Vec<String> {
        view_model.nodes.into_iter().map(|node| node.name).collect()
    }

    #[test]
    fn handle_of_a_folder_with_a_single_crate_shows_that_crate() {
        let folder =
            StubDirectory::new("my-repo").with_file("Cargo.toml", "[package]\nname = \"shop\"\n");
        let use_case = ScanRepositoryUseCase::new(Rc::new(RingLayout));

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
        let use_case = ScanRepositoryUseCase::new(Rc::new(RingLayout));

        assert_eq!(
            node_names(use_case.handle(&folder)),
            vec!["tools", "secret", "Api", "web"]
        );
    }
}
