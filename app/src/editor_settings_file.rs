use std::fs;
use std::path::PathBuf;

use use_cases::{Editor, EditorSettings};

/// The editor's name and command, one per line, in the user's config folder.
pub struct EditorSettingsFile {
    path: PathBuf,
}

impl EditorSettingsFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// `%APPDATA%` on Windows, `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
    pub fn in_config_folder() -> Self {
        let config = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_default();
        Self::new(config.join("code-navigator").join("editor"))
    }
}

impl EditorSettings for EditorSettingsFile {
    /// Nothing when the file is missing or no longer holds a valid command.
    fn load(&self) -> Option<Editor> {
        let content = fs::read_to_string(&self.path).ok()?;
        let mut lines = content.lines();
        let (name, command) = (lines.next()?, lines.next()?);
        Editor::is_valid_command(command).then(|| Editor {
            name: name.to_string(),
            command: command.to_string(),
        })
    }

    fn save(&self, editor: &Editor) -> Result<(), String> {
        let write = || {
            fs::create_dir_all(self.path.parent().unwrap_or(&self.path))?;
            fs::write(&self.path, format!("{}\n{}\n", editor.name, editor.command))
        };
        write().map_err(|error| format!("The editor could not be saved: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_editor_loads_again() {
        let path = std::env::temp_dir()
            .join("code-navigator-test-settings")
            .join("editor");
        let settings = EditorSettingsFile::new(&path);
        let editor = Editor::custom("vim +{line} {file}").unwrap();

        settings.save(&editor).unwrap();

        assert_eq!(settings.load(), Some(editor));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn a_missing_file_loads_nothing() {
        assert_eq!(
            EditorSettingsFile::new("/nonexistent/code-navigator/editor").load(),
            None
        );
    }
}
