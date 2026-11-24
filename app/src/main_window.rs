use std::sync::mpsc::Receiver;

use eframe::egui::{CentralPanel, Context, ViewportCommand};
use use_cases::Repository;

use crate::ScanResult;

use crate::graph_renderer::GraphRenderer;

pub struct MainWindow {
    title: String,
    scan: Receiver<ScanResult>,
    state: ScanState,
}

enum ScanState {
    Scanning,
    Done(GraphRenderer),
    Failed(String),
}

impl MainWindow {
    pub fn showing(repository: &Repository, scan: Receiver<ScanResult>) -> Self {
        Self {
            title: repository.to_string(),
            scan,
            state: ScanState::Scanning,
        }
    }

    pub fn run(self) -> eframe::Result {
        eframe::run_native(
            crate::APP_NAME,
            eframe::NativeOptions::default(),
            Box::new(|_cc| Ok(Box::new(self))),
        )
    }

    fn receive_scan(&mut self) {
        match self.scan.try_recv() {
            Ok(Ok(view_model)) => self.state = ScanState::Done(GraphRenderer::new(view_model)),
            Ok(Err(message)) => self.state = ScanState::Failed(message),
            Err(_) => {}
        }
    }

    fn show_title(&self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Title(self.title.clone()));
    }
}

impl eframe::App for MainWindow {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.receive_scan();
        self.show_title(ui.ctx());
        CentralPanel::default().show(ui, |ui| match &self.state {
            ScanState::Scanning => show_scanning_hint(ui),
            ScanState::Done(graph) => graph.show(ui),
            ScanState::Failed(message) => {
                ui.label(format!("Scan failed: {message}"));
            }
        });
    }
}

fn show_scanning_hint(ui: &mut eframe::egui::Ui) {
    ui.label("Scanning...");
    ui.ctx().request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::ViewportId;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use use_cases::GraphViewModel;

    fn showing(folder: &str) -> MainWindow {
        MainWindow::showing(
            &Repository::new(folder).unwrap(),
            std::sync::mpsc::channel().1,
        )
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

    #[test]
    fn shows_a_scanning_hint_until_the_scan_arrives() {
        let (_scan_in_progress, scan) = std::sync::mpsc::channel();
        let window = MainWindow::showing(&Repository::new("/home/me/shop").unwrap(), scan);
        let mut harness = Harness::new_eframe(|_cc| window);

        harness.step();

        assert!(harness.query_by_label("Scanning...").is_some());
    }

    #[test]
    fn shows_the_graph_once_the_scan_arrives() {
        let (scan_result, scan) = std::sync::mpsc::channel();
        scan_result.send(Ok(graph_with_node("shop"))).unwrap();
        let window = MainWindow::showing(&Repository::new("/home/me/shop").unwrap(), scan);
        let mut harness = Harness::new_eframe(|_cc| window);

        harness.step();

        assert!(harness.query_by_label("shop").is_some());
        assert!(harness.query_by_label("Scanning...").is_none());
    }

    #[test]
    fn shows_why_the_scan_failed() {
        let (scan_result, scan) = std::sync::mpsc::channel();
        scan_result
            .send(Err("index out of bounds".to_string()))
            .unwrap();
        let window = MainWindow::showing(&Repository::new("/home/me/shop").unwrap(), scan);
        let mut harness = Harness::new_eframe(|_cc| window);

        harness.step();

        assert!(
            harness
                .query_by_label("Scan failed: index out of bounds")
                .is_some()
        );
        assert!(harness.query_by_label("Scanning...").is_none());
    }

    fn graph_with_node(name: &str) -> GraphViewModel {
        GraphViewModel {
            nodes: vec![use_cases::NodeViewModel {
                name: name.to_string(),
                x: 0.0,
                y: 0.0,
                radius: 50.0,
                color: [40, 90, 60],
                error: None,
            }],
        }
    }
}
