use eframe::egui::{Context, ViewportCommand};
use use_cases::Repository;

pub struct MainWindow {
    title: String,
}

impl MainWindow {
    pub fn showing(repository: &Repository) -> Self {
        Self {
            title: repository.to_string(),
        }
    }

    pub fn run(self) -> eframe::Result {
        eframe::run_native(
            crate::APP_NAME,
            eframe::NativeOptions::default(),
            Box::new(|_cc| Ok(Box::new(self))),
        )
    }

    fn show_title(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Title(self.title.clone()));
    }
}

impl eframe::App for MainWindow {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.show_title(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::ViewportId;
    use egui_kittest::Harness;

    fn showing(folder: &str) -> MainWindow {
        MainWindow::showing(&Repository::new(folder).unwrap())
    }

    fn commands_after_one_frame(window: MainWindow) -> Vec<ViewportCommand> {
        let mut harness = Harness::new_eframe(|_cc| window);
        harness.step();
        harness.output().viewport_output[&ViewportId::ROOT]
            .commands
            .clone()
    }

    #[test]
    fn shows_the_repository_as_window_title() {
        let commands = commands_after_one_frame(showing("/home/me/shop"));

        assert!(commands.contains(&ViewportCommand::Title("/home/me/shop".into())));
    }
}
