use std::rc::Rc;

use domain::{InvalidRepository, Repository};

use super::SelectRepository;
use crate::{RepositoryDto, RepositoryPresenter, RepositorySelector};

pub struct SelectRepositoryUseCase {
    selector: Rc<dyn RepositorySelector>,
    presenter: Rc<dyn RepositoryPresenter>,
}

impl SelectRepositoryUseCase {
    pub fn new(
        selector: Rc<dyn RepositorySelector>,
        presenter: Rc<dyn RepositoryPresenter>,
    ) -> Self {
        Self {
            selector,
            presenter,
        }
    }

    pub fn handle(&self, _command: SelectRepository) -> Result<(), InvalidRepository> {
        match self.selector.select() {
            Some(path) => self.present(Repository::new(&path)?),
            None => self.presenter.selection_canceled(),
        }
        Ok(())
    }

    fn present(&self, repository: Repository) {
        self.presenter.present(RepositoryDto {
            text: repository.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;
    use crate::RepositoryDto;

    #[derive(Default)]
    struct PresenterSpy {
        presented: RefCell<Vec<String>>,
        canceled: Cell<bool>,
    }

    impl RepositoryPresenter for PresenterSpy {
        fn present(&self, repository: RepositoryDto) {
            self.presented.borrow_mut().push(repository.text);
        }

        fn selection_canceled(&self) {
            self.canceled.set(true);
        }
    }

    impl PresenterSpy {
        fn presented(&self) -> Vec<String> {
            self.presented.borrow().clone()
        }
    }

    struct SelectorStub(Option<String>);

    impl RepositorySelector for SelectorStub {
        fn select(&self) -> Option<String> {
            self.0.clone()
        }
    }

    fn selecting(path: &str) -> Rc<SelectorStub> {
        Rc::new(SelectorStub(Some(path.to_string())))
    }

    #[test]
    fn handle_presents_the_selected_repository() {
        let spy = Rc::new(PresenterSpy::default());
        let use_case = SelectRepositoryUseCase::new(selecting("/home/me/shop"), spy.clone());

        use_case.handle(SelectRepository).unwrap();

        assert_eq!(spy.presented(), ["/home/me/shop"]);
    }

    #[test]
    fn handle_presents_whichever_repository_was_selected() {
        let spy = Rc::new(PresenterSpy::default());
        let use_case = SelectRepositoryUseCase::new(selecting("/srv/work/api"), spy.clone());

        use_case.handle(SelectRepository).unwrap();

        assert_eq!(spy.presented(), ["/srv/work/api"]);
    }

    #[test]
    fn handle_with_blank_text_hands_back_the_input_error() {
        let spy = Rc::new(PresenterSpy::default());
        let use_case = SelectRepositoryUseCase::new(selecting("   "), spy.clone());

        let result = use_case.handle(SelectRepository);

        assert!(result.is_err());
        assert!(spy.presented().is_empty());
    }

    #[test]
    fn handle_presents_the_repository_without_surrounding_whitespace() {
        let spy = Rc::new(PresenterSpy::default());
        let use_case = SelectRepositoryUseCase::new(selecting("  /home/me/shop "), spy.clone());

        use_case.handle(SelectRepository).unwrap();

        assert_eq!(spy.presented(), ["/home/me/shop"]);
    }

    #[test]
    fn handle_tells_the_presenter_when_the_selection_is_canceled() {
        let spy = Rc::new(PresenterSpy::default());
        let use_case = SelectRepositoryUseCase::new(Rc::new(SelectorStub(None)), spy.clone());

        let _ = use_case.handle(SelectRepository);

        assert!(spy.canceled.get());
    }
}
