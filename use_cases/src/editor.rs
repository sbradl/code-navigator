/// An external tool to view and change code, opened by a command like `code --goto {file}:{line}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Editor {
    pub name: String,
    pub command: String,
}

#[derive(Debug, PartialEq)]
pub struct InvalidEditor;

const CUSTOM: &str = "Custom";

impl Editor {
    pub fn presets() -> Vec<Editor> {
        [
            ("Visual Studio Code", "code --goto {file}:{line}"),
            ("JetBrains Rider", "rider --line {line} {file}"),
            ("Zed", "zed {file}:{line}"),
            ("Sublime Text", "subl {file}:{line}"),
            ("Visual Studio", "devenv /Edit {file}"),
            ("Neovim in Windows Terminal", "wt nvim +{line} {file}"),
            ("Neovim in kitty", "kitty nvim +{line} {file}"),
            ("Neovim in WezTerm", "wezterm start -- nvim +{line} {file}"),
            ("Neovim in Konsole", "konsole -e nvim +{line} {file}"),
        ]
        .into_iter()
        .map(|(name, command)| Editor {
            name: name.to_string(),
            command: command.to_string(),
        })
        .collect()
    }

    pub fn custom(command: &str) -> Result<Editor, InvalidEditor> {
        match Self::is_valid_command(command) {
            true => Ok(Editor {
                name: CUSTOM.to_string(),
                command: command.trim().to_string(),
            }),
            false => Err(InvalidEditor),
        }
    }

    /// A program followed by arguments, one of which names `{file}`.
    pub fn is_valid_command(command: &str) -> bool {
        let words = words(command);
        words.len() > 1 && words[1..].iter().any(|word| word.contains("{file}"))
    }

    pub fn is_custom(&self) -> bool {
        self.name == CUSTOM
    }

    /// The program and its arguments that open `file` at `line`.
    pub fn command_line(&self, file: &str, line: usize) -> (String, Vec<String>) {
        let mut words = words(&self.command).into_iter();
        let program = words.next().unwrap_or_default();
        let arguments = words
            .map(|word| {
                word.replace("{file}", file)
                    .replace("{line}", &line.to_string())
            })
            .collect();
        (program, arguments)
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::presets().remove(0)
    }
}

/// Words split at spaces; double quotes keep a word with spaces, like a program path on Windows.
fn words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for character in command.trim().chars() {
        match character {
            '"' => quoted = !quoted,
            ' ' if !quoted => words.extend((!word.is_empty()).then(|| std::mem::take(&mut word))),
            character => word.push(character),
        }
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_fills_in_file_and_line_and_keeps_a_file_with_spaces_one_argument() {
        let (program, arguments) = Editor::default().command_line("/home/me/my shop/Cart.cs", 42);

        assert_eq!(program, "code");
        assert_eq!(arguments, vec!["--goto", "/home/me/my shop/Cart.cs:42"]);
    }

    #[test]
    fn neovim_opens_at_the_line_inside_a_terminal() {
        let kitty = Editor::presets()
            .into_iter()
            .find(|editor| editor.name == "Neovim in kitty")
            .unwrap();

        assert_eq!(
            kitty.command_line("/src/a.cs", 7),
            (
                "kitty".to_string(),
                vec![
                    "nvim".to_string(),
                    "+7".to_string(),
                    "/src/a.cs".to_string()
                ]
            )
        );
    }

    #[test]
    fn a_quoted_program_path_stays_one_word() {
        let editor = Editor::custom("\"C:\\Program Files\\Editor\\edit.exe\" -n {file}").unwrap();

        assert_eq!(
            editor.command_line("a.cs", 1).0,
            "C:\\Program Files\\Editor\\edit.exe"
        );
    }

    #[test]
    fn a_custom_command_needs_a_program_and_the_file() {
        assert_eq!(Editor::custom("vim"), Err(InvalidEditor));
        assert_eq!(Editor::custom("  "), Err(InvalidEditor));
        assert!(Editor::custom("vim +{line} {file}").is_ok());
    }
}
