#[derive(Debug, PartialEq)]
pub struct Repository {
    path: String,
}

#[derive(Debug)]
pub struct InvalidRepository;

impl Repository {
    pub fn new(path: &str) -> Result<Repository, InvalidRepository> {
        if !Self::is_valid(path) {
            return Err(InvalidRepository);
        }
        Ok(Repository {
            path: path.trim().to_string(),
        })
    }

    pub fn is_valid(path: &str) -> bool {
        !path.trim().is_empty()
    }
}

impl std::fmt::Display for Repository {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_with_folder_keeps_the_folder() {
        let repository = Repository::new("/home/me/shop").unwrap();

        assert_eq!(repository.to_string(), "/home/me/shop");
    }

    #[test]
    fn new_with_empty_text_is_an_input_error() {
        assert!(Repository::new("").is_err());
    }

    #[test]
    fn new_with_whitespace_only_text_is_an_input_error() {
        assert!(Repository::new("  \t ").is_err());
    }

    #[test]
    fn new_with_surrounding_whitespace_keeps_the_trimmed_folder() {
        assert_eq!(
            Repository::new("  /home/me/shop \t").unwrap().to_string(),
            "/home/me/shop"
        );
    }

    #[test]
    fn repositories_for_the_same_folder_are_equal() {
        assert_eq!(
            Repository::new(" /home/me/shop ").unwrap(),
            Repository::new("/home/me/shop").unwrap()
        );
    }

    #[test]
    fn is_valid_for_a_folder() {
        assert!(Repository::is_valid("/home/me/shop"));
    }

    #[test]
    fn is_valid_rejects_whitespace_only_text() {
        assert!(!Repository::is_valid("  \t "));
    }

    #[test]
    fn prints_as_its_folder() {
        assert_eq!(
            Repository::new("/home/me/shop").unwrap().to_string(),
            "/home/me/shop"
        );
    }
}
