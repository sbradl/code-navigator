/// The commit the diff compares against.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ReferenceCommit {
    #[default]
    LastCommit,
    /// The state of the last push.
    LastPush,
    Specific(String),
}

#[derive(Debug, PartialEq)]
pub struct InvalidCommit;

impl ReferenceCommit {
    pub fn specific(text: &str) -> Result<ReferenceCommit, InvalidCommit> {
        match Self::is_valid(text) {
            true => Ok(ReferenceCommit::Specific(text.trim().to_string())),
            false => Err(InvalidCommit),
        }
    }

    /// A commit name like `a1b2c3d`, `main` or `HEAD~2`; a leading `-` would read as an option of git.
    pub fn is_valid(text: &str) -> bool {
        let text = text.trim();
        !text.is_empty() && !text.starts_with('-') && !text.contains(char::is_whitespace)
    }

    /// The name git knows the commit by.
    pub fn revision(&self) -> &str {
        match self {
            ReferenceCommit::LastCommit => "HEAD",
            ReferenceCommit::LastPush => "@{push}",
            ReferenceCommit::Specific(commit) => commit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_specific_commit_keeps_its_trimmed_name() {
        assert_eq!(
            ReferenceCommit::specific(" a1b2c3d ").unwrap().revision(),
            "a1b2c3d"
        );
    }

    #[test]
    fn blank_text_an_option_or_spaces_are_no_commit() {
        for text in ["  ", "--output=/tmp/x", "a b"] {
            assert_eq!(
                ReferenceCommit::specific(text),
                Err(InvalidCommit),
                "{text}"
            );
        }
    }
}
