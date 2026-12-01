use std::fs;

/// Saves text to a file the developer picks.
pub trait FileSaver {
    /// `Ok` also when the developer cancels.
    fn save(&self, suggested_name: &str, content: &str) -> Result<(), String>;
}

/// Asks with the operating system's save dialog.
pub struct DialogFileSaver;

impl FileSaver for DialogFileSaver {
    fn save(&self, suggested_name: &str, content: &str) -> Result<(), String> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(suggested_name)
            .save_file()
        else {
            return Ok(());
        };
        fs::write(&path, content)
            .map_err(|error| format!("{} could not be saved: {error}", path.display()))
    }
}
