const APP_NAME: &str = "code navigator";

mod error_message;
mod file_system;
mod file_system_repository_selector;
mod graph_renderer;
mod main_window;

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub use error_message::show_error;
pub use file_system::FileSystemDirectory;
pub use file_system_repository_selector::FileSystemRepositorySelector;
pub use main_window::MainWindow;
use use_cases::{
    GraphViewModel, InvalidRepository, Repository, RepositorySelector, RingLayout,
    ScanRepositoryUseCase, SelectRepositoryUseCase,
};

/// `None` when the developer canceled the selection.
pub fn start(
    selector: Rc<dyn RepositorySelector>,
) -> Result<Option<MainWindow>, InvalidRepository> {
    let repository = SelectRepositoryUseCase::new(selector).handle()?;
    Ok(repository
        .map(|repository| MainWindow::showing(&repository, scan_in_background(&repository))))
}

/// The scan result, or the message of a crashed scan.
pub type ScanResult = Result<GraphViewModel, String>;

fn scan_in_background(repository: &Repository) -> Receiver<ScanResult> {
    let path = repository.to_string();
    run_in_background(move || scan(path))
}

fn run_in_background(
    work: impl FnOnce() -> GraphViewModel + Send + 'static,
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

fn scan(path: String) -> GraphViewModel {
    let folder = FileSystemDirectory::new(path);
    ScanRepositoryUseCase::new(Rc::new(RingLayout)).handle(&folder)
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
