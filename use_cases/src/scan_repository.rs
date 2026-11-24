use std::rc::Rc;

use crate::{Directory, GraphLayout, GraphViewModel, RustVisitor, Visitor};

pub struct ScanRepositoryUseCase {
    layout: Rc<dyn GraphLayout>,
}

impl ScanRepositoryUseCase {
    pub fn new(layout: Rc<dyn GraphLayout>) -> Self {
        Self { layout }
    }

    pub fn handle(&self, folder: &dyn Directory) -> GraphViewModel {
        let mut visitor = RustVisitor::default();
        visitor.visit_directory(folder);
        self.layout.layout(&visitor.graph())
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::{File, RingLayout};

    struct StubFolder {
        name: String,
        cargo_toml: String,
    }

    struct StubFile(String);

    impl Directory for StubFolder {
        fn name(&self) -> String {
            self.name.clone()
        }

        fn directories(&self) -> io::Result<Vec<Box<dyn Directory>>> {
            Ok(Vec::new())
        }

        fn files(&self) -> io::Result<Vec<Box<dyn File>>> {
            Ok(vec![Box::new(StubFile(self.cargo_toml.clone()))])
        }
    }

    impl File for StubFile {
        fn name(&self) -> String {
            "Cargo.toml".to_string()
        }

        fn content(&self) -> io::Result<String> {
            Ok(self.0.clone())
        }
    }

    fn node_names(view_model: GraphViewModel) -> Vec<String> {
        view_model.nodes.into_iter().map(|node| node.name).collect()
    }

    #[test]
    fn handle_of_a_folder_with_a_single_crate_shows_that_crate() {
        let folder = StubFolder {
            name: "my-repo".to_string(),
            cargo_toml: "[package]\nname = \"shop\"\n".to_string(),
        };
        let use_case = ScanRepositoryUseCase::new(Rc::new(RingLayout));

        assert_eq!(node_names(use_case.handle(&folder)), vec!["shop"]);
    }
}
