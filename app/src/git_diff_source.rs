use std::path::PathBuf;
use std::process::Command;

use use_cases::{DiffSource, ReferenceCommit};

/// Asks the git command line, so no git library is needed; paths come relative to the repository folder.
pub struct GitDiffSource {
    folder: PathBuf,
}

impl GitDiffSource {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }

    fn git(&self, arguments: &[&str]) -> Result<String, String> {
        let mut command = Command::new("git");
        command
            .current_dir(&self.folder)
            .args(["-c", "core.quotePath=false"])
            .args(arguments);
        hide_console_window(&mut command);
        let output = command
            .output()
            .map_err(|error| format!("git did not start: {error}"))?;
        match output.status.success() {
            true => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        }
    }

    /// New files git does not know yet count as added throughout.
    fn untracked_files(&self) -> Result<String, String> {
        let names = self.git(&["ls-files", "--others", "--exclude-standard", "-z"])?;
        Ok(names
            .split('\0')
            .filter(|name| !name.is_empty())
            .filter_map(|name| {
                Some(added_file(
                    name,
                    &std::fs::read_to_string(self.folder.join(name)).ok()?,
                ))
            })
            .collect())
    }
}

impl DiffSource for GitDiffSource {
    fn diff_against(&self, reference: &ReferenceCommit) -> Result<String, String> {
        // `--relative`: a repository folder below git's top folder sees only its own files, relative to it
        let tracked = self.git(&[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            "--relative",
            reference.revision(),
            "--",
        ])?;
        Ok(tracked + &self.untracked_files()?)
    }
}

fn added_file(name: &str, content: &str) -> String {
    let lines: String = content.lines().map(|line| format!("+{line}\n")).collect();
    let count = content.lines().count();
    format!(
        "diff --git a/{name} b/{name}\nnew file\n--- /dev/null\n+++ b/{name}\n@@ -0,0 +1,{count} @@\n{lines}"
    )
}

#[cfg(windows)]
fn hide_console_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console_window(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;
    use use_cases::Diff;

    #[test]
    fn an_added_file_parses_as_changed_on_every_line() {
        let diff = Diff::parse(&added_file("src/new.rs", "fn a() {}\nfn b() {}\n"));

        assert_eq!(diff.files[0].file, "src/new.rs");
        assert_eq!(diff.files[0].hunks[0].changed, vec![(1, 2)]);
    }

    #[test]
    fn a_folder_outside_git_gives_gits_error() {
        let folder = std::env::temp_dir().join("code-navigator-not-a-repository");
        std::fs::create_dir_all(&folder).unwrap();

        let result = GitDiffSource::new(&folder).diff_against(&ReferenceCommit::LastCommit);

        assert!(result.is_err_and(|error| !error.is_empty()));
    }
}
