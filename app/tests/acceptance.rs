use std::cell::Cell;
use std::rc::Rc;

use use_cases::RepositorySelector;

struct SelectorStub {
    asked: Cell<u32>,
    folder: Option<String>,
}

impl RepositorySelector for SelectorStub {
    fn select(&self) -> Option<String> {
        self.asked.set(self.asked.get() + 1);
        self.folder.clone()
    }
}

fn selecting(folder: &str) -> Rc<SelectorStub> {
    Rc::new(SelectorStub {
        asked: Cell::new(0),
        folder: Some(folder.into()),
    })
}

fn canceling() -> Rc<SelectorStub> {
    Rc::new(SelectorStub {
        asked: Cell::new(0),
        folder: None,
    })
}

#[test]
fn starting_the_app_asks_to_select_a_repository() {
    let selector = selecting("/home/me/shop");

    let _window = app::start(selector.clone()).unwrap().expect("window");

    assert_eq!(selector.asked.get(), 1);
}

#[test]
fn the_main_window_shows_the_selected_repository_as_title() {
    let window = app::start(selecting("/home/me/shop"))
        .unwrap()
        .expect("window");
    let mut harness = egui_kittest::Harness::new_eframe(|_cc| window);

    harness.step();

    // app has no egui dependency, so it checks the printed window commands instead of comparing them
    let commands = &harness.output().viewport_output[&harness.ctx.viewport_id()].commands;
    assert!(format!("{commands:?}").contains(r#"Title("/home/me/shop")"#));
}

#[test]
fn canceling_the_selection_opens_no_window() {
    assert!(app::start(canceling()).unwrap().is_none());
}
