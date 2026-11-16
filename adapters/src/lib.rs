const APP_NAME: &str = "code navigator";

mod error_message;
mod file_system_repository_selector;
mod main_window;

pub use error_message::show_error;
pub use file_system_repository_selector::FileSystemRepositorySelector;
pub use main_window::MainWindow;
