// no console window beside the app on Windows; debug builds keep it for messages
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::rc::Rc;

use app::{FileSystemRepositorySelector, MainWindow, show_error};

fn main() -> ExitCode {
    match app::start(Rc::new(FileSystemRepositorySelector)) {
        Ok(Some(window)) => open(window),
        Ok(None) => ExitCode::SUCCESS,
        Err(_) => report_invalid_repository(),
    }
}

fn open(window: MainWindow) -> ExitCode {
    match window.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn report_invalid_repository() -> ExitCode {
    show_error("The selected folder is not a valid repository.");
    ExitCode::FAILURE
}
