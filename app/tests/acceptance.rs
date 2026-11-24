use std::cell::Cell;
use std::rc::Rc;

use eframe::egui::ViewportCommand;
use egui_kittest::kittest::Queryable;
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

    let commands = &harness.output().viewport_output[&harness.ctx.viewport_id()].commands;
    assert!(commands.contains(&ViewportCommand::Title("/home/me/shop".into())));
}

#[test]
fn canceling_the_selection_opens_no_window() {
    assert!(app::start(canceling()).unwrap().is_none());
}

#[test]
fn the_graph_shows_the_top_level_nodes_of_the_selected_repository_by_name() {
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    let workspace_name = root.file_name().unwrap().to_str().unwrap().to_owned();
    let window = app::start(selecting(root.to_str().unwrap()))
        .unwrap()
        .expect("window");
    let mut harness = egui_kittest::Harness::new_eframe(|_cc| window);

    for _ in 0..100 {
        harness.step();
        if harness.query_by_label(&workspace_name).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(harness.query_by_label(&workspace_name).is_some());
}
