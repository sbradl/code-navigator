use use_cases::RepositorySelector;

pub struct FileSystemRepositorySelector;

impl RepositorySelector for FileSystemRepositorySelector {
    /// A folder given on the command line, like `app ~/shop`, skips the dialog.
    fn select(&self) -> Option<String> {
        if let Some(folder) = std::env::args().nth(1) {
            return Some(folder);
        }
        rfd::FileDialog::new()
            .set_title("Select repository")
            .pick_folder()
            // a folder name that is not valid UTF-8 becomes empty text, which the use case rejects as an input error
            .map(|folder| folder.to_str().unwrap_or_default().to_owned())
    }
}
