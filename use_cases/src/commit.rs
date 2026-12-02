use std::rc::Rc;

/// A commit the developer can choose as reference commit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub hash: String,
    pub date: String,
    pub author: String,
    pub message: String,
}

impl Commit {
    /// Like `a1b2c3d  2026-11-30 14:02  Ada  Add the cart`.
    pub fn label(&self) -> String {
        let short = self.hash.get(..7).unwrap_or(&self.hash);
        format!("{short}  {}  {}  {}", self.date, self.author, self.message)
    }

    /// Whether the hash starts with `filter`, or message or author contain it, ignoring case.
    pub fn matches(&self, filter: &str) -> bool {
        let filter = filter.trim().to_lowercase();
        self.hash.starts_with(&filter)
            || self.message.to_lowercase().contains(&filter)
            || self.author.to_lowercase().contains(&filter)
    }
}

/// The commits of the repository.
pub trait CommitHistory {
    /// The commits of the last week, or the last 10 if those are more; newest first.
    fn recent_commits(&self) -> Result<Vec<Commit>, String>;
}

pub struct ListRecentCommitsUseCase {
    history: Rc<dyn CommitHistory>,
}

impl ListRecentCommitsUseCase {
    pub fn new(history: Rc<dyn CommitHistory>) -> Self {
        Self { history }
    }

    /// No commits when git cannot list them; the diff shows git's error already.
    pub fn handle(&self) -> Vec<Commit> {
        self.history.recent_commits().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit() -> Commit {
        Commit {
            hash: "a1b2c3d4e5".to_string(),
            date: "2026-11-30 14:02".to_string(),
            author: "Ada".to_string(),
            message: "Add the cart".to_string(),
        }
    }

    #[test]
    fn a_commit_is_found_by_hash_start_message_or_author_ignoring_case() {
        for filter in ["a1b2", "CART", "ada", " cart "] {
            assert!(commit().matches(filter), "{filter}");
        }
        assert!(!commit().matches("b2c3"));
    }

    #[test]
    fn the_label_shows_short_hash_date_author_and_message() {
        assert_eq!(
            commit().label(),
            "a1b2c3d  2026-11-30 14:02  Ada  Add the cart"
        );
    }
}
