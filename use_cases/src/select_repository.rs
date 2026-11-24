use std::rc::Rc;

use crate::{InvalidRepository, Repository, RepositorySelector};

pub struct SelectRepositoryUseCase {
    selector: Rc<dyn RepositorySelector>,
}

impl SelectRepositoryUseCase {
    pub fn new(selector: Rc<dyn RepositorySelector>) -> Self {
        Self { selector }
    }

    /// `None` when the developer canceled the selection.
    pub fn handle(&self) -> Result<Option<Repository>, InvalidRepository> {
        self.selector
            .select()
            .map(|path| Repository::new(&path))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SelectorStub(Option<String>);

    impl RepositorySelector for SelectorStub {
        fn select(&self) -> Option<String> {
            self.0.clone()
        }
    }

    fn selecting(path: &str) -> SelectRepositoryUseCase {
        SelectRepositoryUseCase::new(Rc::new(SelectorStub(Some(path.to_string()))))
    }

    fn selected(path: &str) -> String {
        selecting(path).handle().unwrap().unwrap().to_string()
    }

    #[test]
    fn handle_returns_the_selected_repository() {
        assert_eq!(selected("/home/me/shop"), "/home/me/shop");
    }

    #[test]
    fn handle_returns_whichever_repository_was_selected() {
        assert_eq!(selected("/srv/work/api"), "/srv/work/api");
    }

    #[test]
    fn handle_with_blank_text_hands_back_the_input_error() {
        assert!(selecting("   ").handle().is_err());
    }

    #[test]
    fn handle_returns_the_repository_without_surrounding_whitespace() {
        assert_eq!(selected("  /home/me/shop "), "/home/me/shop");
    }

    #[test]
    fn handle_returns_nothing_when_the_selection_is_canceled() {
        let use_case = SelectRepositoryUseCase::new(Rc::new(SelectorStub(None)));

        assert!(use_case.handle().unwrap().is_none());
    }
}
