const APP_NAME: &str = "code navigator";

mod error_message;
mod file_system;
mod file_system_repository_selector;
mod main_window;

use std::rc::Rc;

pub use error_message::show_error;
pub use file_system::FileSystemDirectory;
pub use file_system_repository_selector::FileSystemRepositorySelector;
pub use main_window::MainWindow;
use use_cases::{InvalidRepository, RepositorySelector, SelectRepositoryUseCase};

/// `None` when the developer canceled the selection.
pub fn start(
    selector: Rc<dyn RepositorySelector>,
) -> Result<Option<MainWindow>, InvalidRepository> {
    let repository = SelectRepositoryUseCase::new(selector).handle()?;
    Ok(repository.map(|repository| MainWindow::showing(&repository)))
}
