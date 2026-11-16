use std::rc::Rc;

use adapters::MainWindow;
use domain::InvalidRepository;
use use_cases::{RepositorySelector, SelectRepository, SelectRepositoryUseCase};

pub fn start(
    selector: Rc<dyn RepositorySelector>,
) -> Result<Option<MainWindow>, InvalidRepository> {
    let window = MainWindow::default();
    let use_case = SelectRepositoryUseCase::new(selector, Rc::new(window.clone()));
    use_case.handle(SelectRepository)?;
    if window.selection_was_canceled() {
        return Ok(None);
    }
    Ok(Some(window))
}
