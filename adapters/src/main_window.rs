use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use eframe::egui::{Context, ViewportCommand};
use use_cases::{RepositoryDto, RepositoryPresenter};

#[derive(Clone, Default)]
pub struct MainWindow {
    title: Rc<RefCell<String>>,
    canceled: Rc<Cell<bool>>,
}

impl MainWindow {
    pub fn run(self) -> eframe::Result {
        eframe::run_native(
            crate::APP_NAME,
            eframe::NativeOptions::default(),
            Box::new(|_cc| Ok(Box::new(self))),
        )
    }
}

impl RepositoryPresenter for MainWindow {
    fn present(&self, repository: RepositoryDto) {
        *self.title.borrow_mut() = repository.text;
    }

    fn selection_canceled(&self) {
        self.canceled.set(true);
    }
}

impl eframe::App for MainWindow {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.show_title(ui.ctx());
    }
}

impl MainWindow {
    fn show_title(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Title(self.title.borrow().clone()));
    }

    pub fn selection_was_canceled(&self) -> bool {
        self.canceled.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::ViewportId;
    use egui_kittest::Harness;

    fn presenting(text: &str) -> MainWindow {
        let window = MainWindow::default();
        window.present(RepositoryDto { text: text.into() });
        window
    }

    fn commands_after_one_frame(window: MainWindow) -> Vec<ViewportCommand> {
        let mut harness = Harness::new_eframe(|_cc| window);
        harness.step();
        harness.output().viewport_output[&ViewportId::ROOT]
            .commands
            .clone()
    }

    #[test]
    fn shows_the_presented_repository_as_window_title() {
        let commands = commands_after_one_frame(presenting("/home/me/shop"));

        assert!(commands.contains(&ViewportCommand::Title("/home/me/shop".into())));
    }
}
