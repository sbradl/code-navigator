use crate::{Editor, ReferenceCommit};

/// The changes of the repository against a commit, as unified diff, untracked files included.
pub trait DiffSource {
    fn diff_against(&self, reference: &ReferenceCommit) -> Result<String, String>;
}

/// Starts a program without waiting for it.
pub trait ProgramLauncher {
    fn launch(&self, program: &str, arguments: &[String]) -> Result<(), String>;
}

/// Remembers the developer's editor between runs.
pub trait EditorSettings {
    fn load(&self) -> Option<Editor>;
    fn save(&self, editor: &Editor) -> Result<(), String>;
}
