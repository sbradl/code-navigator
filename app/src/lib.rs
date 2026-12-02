const APP_NAME: &str = "code navigator";

mod change_feed;
mod comparison;
mod diff_panel;
mod diff_rows;
mod editor_settings_file;
mod editor_window;
mod error_message;
mod file_saver;
mod file_system;
mod file_system_repository_selector;
mod git_diff_source;
mod graph_renderer;
mod graph_view;
mod main_window;
mod process_launcher;
#[cfg(test)]
mod readme_screenshots;
mod scan;
mod top_bar;
#[cfg(test)]
mod zoom_performance;

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub use change_feed::{ChangeFeed, watch_changes};
pub use editor_settings_file::EditorSettingsFile;
pub use error_message::show_error;
pub use file_saver::{DialogFileSaver, FileSaver};
pub use file_system::FileSystemDirectory;
pub use file_system_repository_selector::FileSystemRepositorySelector;
pub use git_diff_source::GitDiffSource;
pub use main_window::{MainWindow, Services};
pub use process_launcher::ProcessLauncher;
use use_cases::{
    Graph, InvalidRepository, RepositorySelector, ScanReport, ScanRepositoryUseCase,
    SelectRepositoryUseCase,
};

/// `None` when the developer canceled the selection.
pub fn start(
    selector: Rc<dyn RepositorySelector>,
) -> Result<Option<MainWindow>, InvalidRepository> {
    let repository = SelectRepositoryUseCase::new(selector).handle()?;
    Ok(repository.map(|repository| {
        let path = repository.to_string();
        MainWindow::new(repository, services_for(path))
    }))
}

fn services_for(path: String) -> Services {
    Services {
        changes: watch_changes(GitDiffSource::new(&path)),
        scan: Box::new(move || {
            let path = path.clone();
            run_in_background(move || scan(path))
        }),
        launcher: Rc::new(ProcessLauncher),
        editor_settings: Rc::new(EditorSettingsFile::in_config_folder()),
        file_saver: Rc::new(DialogFileSaver),
    }
}

/// The scan result, or the message of a crashed scan.
/// With how long each step took.
pub type ScanResult = Result<(Graph, ScanReport), String>;

fn run_in_background(
    work: impl FnOnce() -> (Graph, ScanReport) + Send + 'static,
) -> Receiver<ScanResult> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        // A send error only means the window is gone.
        let _ = sender.send(panic::catch_unwind(AssertUnwindSafe(work)).map_err(crash_message));
    });
    receiver
}

fn crash_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return message.to_string();
    }
    match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(_) => "unknown error".to_string(),
    }
}

fn scan(path: String) -> (Graph, ScanReport) {
    ScanRepositoryUseCase.handle(&FileSystemDirectory::new(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_crashed_scan_delivers_its_message() {
        let receiver = run_in_background(|| panic!("index out of bounds"));

        assert_eq!(
            receiver.recv_timeout(Duration::from_secs(5)).ok(),
            Some(Err("index out of bounds".to_string()))
        );
    }
}
