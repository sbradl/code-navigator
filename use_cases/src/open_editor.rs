use std::path::Path;
use std::rc::Rc;

use crate::{Editor, ProgramLauncher, Repository, SourceLocation};

pub struct OpenEditorUseCase {
    launcher: Rc<dyn ProgramLauncher>,
}

impl OpenEditorUseCase {
    pub fn new(launcher: Rc<dyn ProgramLauncher>) -> Self {
        Self { launcher }
    }

    /// The error says why the editor did not start.
    pub fn handle(
        &self,
        editor: &Editor,
        repository: &Repository,
        location: &SourceLocation,
    ) -> Result<(), String> {
        let file = Path::new(&repository.to_string()).join(&location.file);
        let (program, arguments) = editor.command_line(&file.to_string_lossy(), location.line);
        self.launcher.launch(&program, &arguments)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    #[derive(Default)]
    struct LauncherSpy(RefCell<Vec<(String, Vec<String>)>>);

    impl ProgramLauncher for LauncherSpy {
        fn launch(&self, program: &str, arguments: &[String]) -> Result<(), String> {
            self.0
                .borrow_mut()
                .push((program.to_string(), arguments.to_vec()));
            Ok(())
        }
    }

    #[test]
    fn opens_the_editor_at_the_file_in_the_repository_and_its_line() {
        let launcher = Rc::new(LauncherSpy::default());
        let location = SourceLocation {
            file: "src/Cart.cs".to_string(),
            line: 12,
            last_line: 20,
        };

        OpenEditorUseCase::new(launcher.clone())
            .handle(
                &Editor::default(),
                &Repository::new("/home/me/shop").unwrap(),
                &location,
            )
            .unwrap();

        assert_eq!(
            launcher.0.borrow()[0],
            (
                "code".to_string(),
                vec![
                    "--goto".to_string(),
                    // Windows joins with a backslash
                    format!(
                        "{}:12",
                        std::path::Path::new("/home/me/shop")
                            .join("src/Cart.cs")
                            .display()
                    )
                ]
            )
        );
    }
}
