use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui::{CentralPanel, Panel, Ui, ViewportCommand};
use use_cases::{
    ChooseEditorUseCase, Diff, Editor, EditorSettings, Graph, OpenEditorUseCase, ProgramLauncher,
    Repository, RingLayout, ShowGraphUseCase,
};

use crate::ScanResult;
use crate::change_feed::ChangeFeed;
use crate::diff_panel::show_diff;
use crate::editor_window::EditorWindow;
use crate::graph_renderer::{GraphAction, GraphRenderer};
use crate::top_bar::{TopBar, TopBarAction};

/// How often the window looks for a finished scan or a new diff.
const CHECK_INTERVAL: Duration = Duration::from_millis(250);

/// What the window needs from outside.
pub struct Services {
    /// Starts a scan of the repository in the background.
    pub scan: Box<dyn Fn() -> Receiver<ScanResult>>,
    pub changes: ChangeFeed,
    pub launcher: Rc<dyn ProgramLauncher>,
    pub editor_settings: Rc<dyn EditorSettings>,
}

pub struct MainWindow {
    repository: Repository,
    scan: Box<dyn Fn() -> Receiver<ScanResult>>,
    scanning: Option<Receiver<ScanResult>>,
    rescan_wanted: bool,
    changes: ChangeFeed,
    graph: GraphState,
    diff: Option<Diff>,
    diff_error: Option<String>,
    selected: Vec<usize>,
    renderer: Option<GraphRenderer>,
    /// The graph or diff changed since the renderer last got a view model.
    outdated: bool,
    show_graph: ShowGraphUseCase,
    open_editor: OpenEditorUseCase,
    choose_editor: ChooseEditorUseCase,
    editor: Editor,
    editor_window: EditorWindow,
    top_bar: TopBar,
    diff_text: Option<String>,
    message: Option<String>,
}

enum GraphState {
    Scanning,
    Done(Graph),
    Failed(String),
}

impl MainWindow {
    pub fn new(repository: Repository, services: Services) -> Self {
        let choose_editor = ChooseEditorUseCase::new(services.editor_settings);
        Self {
            repository,
            scanning: Some((services.scan)()),
            scan: services.scan,
            rescan_wanted: false,
            changes: services.changes,
            graph: GraphState::Scanning,
            diff: None,
            diff_error: None,
            selected: Vec::new(),
            renderer: None,
            outdated: true,
            show_graph: ShowGraphUseCase::new(Rc::new(RingLayout)),
            open_editor: OpenEditorUseCase::new(services.launcher),
            editor: choose_editor.current(),
            choose_editor,
            editor_window: EditorWindow::default(),
            top_bar: TopBar::default(),
            diff_text: None,
            message: None,
        }
    }

    pub fn run(self) -> eframe::Result {
        eframe::run_native(
            crate::APP_NAME,
            eframe::NativeOptions::default(),
            Box::new(|_cc| Ok(Box::new(self))),
        )
    }
}

impl eframe::App for MainWindow {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.receive_scan();
        self.receive_changes();
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Title(self.repository.to_string()));
        ui.ctx().request_repaint_after(CHECK_INTERVAL);
        let top_bar_actions = self.show_top_bar(ui);
        top_bar_actions
            .into_iter()
            .for_each(|action| self.handle_top_bar(action));
        self.show_diff_panel(ui);
        if let Some(editor) = self.editor_window.show(ui.ctx()) {
            self.choose(editor);
        }
        let graph_actions = CentralPanel::default()
            .show(ui, |ui| self.show_graph(ui))
            .inner;
        graph_actions
            .into_iter()
            .for_each(|action| self.handle_graph(action));
    }
}

impl MainWindow {
    fn receive_scan(&mut self) {
        let Some(result) = self
            .scanning
            .as_ref()
            .and_then(|scanning| scanning.try_recv().ok())
        else {
            return;
        };
        self.scanning = None;
        match result {
            Ok(graph) => self.replace_graph(graph),
            Err(message) => self.graph = GraphState::Failed(message),
        }
        if std::mem::take(&mut self.rescan_wanted) {
            self.rescan();
        }
    }

    /// Keeps the selection on the nodes of the same names.
    fn replace_graph(&mut self, graph: Graph) {
        if let GraphState::Done(old) = &self.graph {
            let find = |node: usize| graph.node_named(&old.names_to(node));
            self.selected = self
                .selected
                .iter()
                .filter_map(|node| find(*node))
                .collect();
        }
        self.graph = GraphState::Done(graph);
        self.outdated = true;
    }

    /// A new diff means code changed: the nodes may have changed too.
    fn receive_changes(&mut self) {
        while let Ok(result) = self.changes.diffs.try_recv() {
            match result {
                Ok(diff) => {
                    if self.diff.replace(diff).is_some() {
                        self.rescan();
                    }
                    self.diff_error = None;
                }
                Err(error) => self.diff_error = Some(error),
            }
            self.outdated = true;
        }
    }

    fn rescan(&mut self) {
        match self.scanning {
            Some(_) => self.rescan_wanted = true,
            None => self.scanning = Some((self.scan)()),
        }
    }

    fn show_top_bar(&mut self, ui: &mut Ui) -> Vec<TopBarAction> {
        let path = self.zoom_path();
        let status = self.status();
        let selected = self.selected.len();
        Panel::top("top bar")
            .show(ui, |ui| self.top_bar.show(ui, &path, &status, selected))
            .inner
    }

    /// Where the middle of the view is.
    fn zoom_path(&self) -> Vec<(usize, String)> {
        match (&self.graph, &self.renderer) {
            (GraphState::Done(graph), Some(renderer)) => renderer
                .location()
                .iter()
                .map(|node| (*node, graph.nodes[*node].name.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn status(&self) -> String {
        if let Some(message) = self.message.as_ref().or(self.diff_error.as_ref()) {
            return message.clone();
        }
        match &self.diff {
            Some(diff) => format!("{} changed files", diff.files.len()),
            None => "Looking for changes...".to_string(),
        }
    }

    fn handle_top_bar(&mut self, action: TopBarAction) {
        match action {
            TopBarAction::ZoomTo(node) => self.zoom_to(node),
            TopBarAction::Compare(reference) => {
                // a send error only means the change feed is gone
                let _ = self.changes.reference.send(reference);
            }
            TopBarAction::ShowDiff => self.show_diff_of(self.selected.clone()),
            TopBarAction::ChooseEditor => self.editor_window.open(&self.editor),
        }
    }

    fn show_diff_panel(&mut self, ui: &mut Ui) {
        let Some(text) = &self.diff_text else {
            return;
        };
        let close = Panel::right("diff")
            .default_size(500.0)
            .show(ui, |ui| show_diff(ui, text))
            .inner;
        if close {
            self.diff_text = None;
        }
    }

    fn show_diff_of(&mut self, nodes: Vec<usize>) {
        if let (GraphState::Done(graph), Some(diff)) = (&self.graph, &self.diff) {
            self.diff_text = Some(diff.text_for(graph, &nodes));
        }
    }

    fn choose(&mut self, editor: Editor) {
        self.message = self.choose_editor.handle(&editor).err();
        self.editor = editor;
    }

    fn show_graph(&mut self, ui: &mut Ui) -> Vec<GraphAction> {
        let GraphState::Done(graph) = &self.graph else {
            show_scan_state(ui, &self.graph);
            return Vec::new();
        };
        if std::mem::take(&mut self.outdated) {
            let view_model = self
                .show_graph
                .handle(graph, &self.diff.clone().unwrap_or_default());
            match &mut self.renderer {
                Some(renderer) => renderer.replace(view_model),
                None => self.renderer = Some(GraphRenderer::new(view_model)),
            }
        }
        let show_graph = &self.show_graph;
        let dependencies = |shown: &[usize]| show_graph.dependencies(graph, shown);
        match &mut self.renderer {
            Some(renderer) => renderer.show(ui, &self.selected, &dependencies),
            None => Vec::new(),
        }
    }

    fn handle_graph(&mut self, action: GraphAction) {
        match action {
            GraphAction::Select {
                node,
                adding: false,
            } => self.selected = vec![node],
            GraphAction::Select { node, adding: true } => toggle(&mut self.selected, node),
            GraphAction::ClearSelection => self.selected.clear(),
            GraphAction::ZoomTo(node) => self.zoom_to(Some(node)),
            GraphAction::OpenEditor(node) => self.open_editor_at(node),
            GraphAction::ShowDiff(node) => self.show_diff_of(vec![node]),
        }
    }

    fn zoom_to(&mut self, node: Option<usize>) {
        if let Some(renderer) = &mut self.renderer {
            renderer.zoom_to(node);
        }
    }

    fn open_editor_at(&mut self, node: usize) {
        let GraphState::Done(graph) = &self.graph else {
            return;
        };
        if let Some(location) = &graph.nodes[node].location {
            self.message = self
                .open_editor
                .handle(&self.editor, &self.repository, location)
                .err();
        }
    }
}

fn toggle(selected: &mut Vec<usize>, node: usize) {
    match selected.iter().position(|known| *known == node) {
        Some(index) => {
            selected.remove(index);
        }
        None => selected.push(node),
    }
}

fn show_scan_state(ui: &mut Ui, state: &GraphState) {
    match state {
        GraphState::Failed(message) => {
            ui.label(format!("Scan failed: {message}"));
        }
        _ => {
            ui.label("Scanning...");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc::{self, Sender};

    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use use_cases::{Node, ReferenceCommit, SourceLocation};

    use super::*;

    #[derive(Default)]
    struct LauncherSpy(RefCell<Vec<(String, Vec<String>)>>);

    impl ProgramLauncher for LauncherSpy {
        fn launch(&self, program: &str, arguments: &[String]) -> Result<(), String> {
            self.0
                .borrow_mut()
                .push((program.to_string(), arguments.to_vec()));
            Ok(())
        }
    }

    #[derive(Default)]
    struct SettingsSpy(RefCell<Option<Editor>>);

    impl EditorSettings for SettingsSpy {
        fn load(&self) -> Option<Editor> {
            self.0.borrow().clone()
        }

        fn save(&self, editor: &Editor) -> Result<(), String> {
            *self.0.borrow_mut() = Some(editor.clone());
            Ok(())
        }
    }

    /// The window and what it talks to; the scan delivers `graph` each time it starts.
    struct World {
        launcher: Rc<LauncherSpy>,
        settings: Rc<SettingsSpy>,
        scans: Rc<Cell<u32>>,
        diffs: Sender<Result<Diff, String>>,
        references: Receiver<ReferenceCommit>,
    }

    fn window(graph: impl Fn() -> Option<ScanResult> + 'static) -> (MainWindow, World) {
        let (diffs, diff_receiver) = mpsc::channel();
        let (reference, references) = mpsc::channel();
        let scans = Rc::new(Cell::new(0));
        let counted = scans.clone();
        let world = World {
            launcher: Rc::default(),
            settings: Rc::default(),
            scans,
            diffs,
            references,
        };
        let services = Services {
            scan: Box::new(move || {
                counted.set(counted.get() + 1);
                let (sender, receiver) = mpsc::channel();
                if let Some(result) = graph() {
                    sender.send(result).unwrap();
                }
                receiver
            }),
            changes: ChangeFeed {
                diffs: diff_receiver,
                reference,
            },
            launcher: world.launcher.clone(),
            editor_settings: world.settings.clone(),
        };
        (
            MainWindow::new(Repository::new("/home/me/shop").unwrap(), services),
            world,
        )
    }

    /// shop > Cart.cs > Cart, and billing; shop depends on billing.
    fn shop() -> Graph {
        let node = |id: usize, name: &str| Node {
            id,
            name: name.to_string(),
            ..Node::default()
        };
        let mut graph = Graph {
            nodes: vec![node(0, "shop"), node(1, "billing"), node(2, "Cart.cs")],
        };
        graph.nodes[0].children.push(2);
        graph.nodes[2].parent = Some(0);
        graph.nodes[2].location = Some(SourceLocation {
            file: "shop/Cart.cs".to_string(),
            line: 1,
            last_line: 9,
        });
        graph
    }

    const CHANGE: &str = "diff --git a/shop/Cart.cs b/shop/Cart.cs\n--- a/shop/Cart.cs\n+++ b/shop/Cart.cs\n@@ -2 +2 @@\n-old\n+new\n";

    fn harness(window: MainWindow) -> Harness<'static, MainWindow> {
        let mut harness = Harness::new_eframe(|_cc| window);
        harness.run_steps(2);
        harness
    }

    #[test]
    fn shows_the_repository_as_window_title() {
        let (window, _world) = window(|| None);
        let mut harness = Harness::new_eframe(|_cc| window);

        harness.step();

        let commands = &harness.output().viewport_output[&eframe::egui::ViewportId::ROOT].commands;
        assert!(commands.contains(&ViewportCommand::Title("/home/me/shop".into())));
    }

    #[test]
    fn shows_a_scanning_hint_until_the_scan_arrives() {
        let (window, _world) = window(|| None);

        assert!(harness(window).query_by_label("Scanning...").is_some());
    }

    #[test]
    fn shows_the_graph_once_the_scan_arrives() {
        let (window, _world) = window(|| Some(Ok(shop())));

        let harness = harness(window);

        assert!(harness.query_by_label("shop").is_some());
        assert!(harness.query_by_label("Scanning...").is_none());
    }

    #[test]
    fn shows_why_the_scan_failed() {
        let (window, _world) = window(|| Some(Err("index out of bounds".to_string())));

        let harness = harness(window);

        assert!(
            harness
                .query_by_label("Scan failed: index out of bounds")
                .is_some()
        );
    }

    fn zoomed_into_shop(harness: &mut Harness<'static, MainWindow>) {
        harness.get_by_label("shop").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Zoom to").click();
        // the view moves there over several frames
        harness.run_steps(60);
    }

    #[test]
    fn zoom_to_moves_onto_the_node_and_shows_its_children_and_all_nodes_moves_back() {
        let (window, _world) = window(|| Some(Ok(shop())));
        let mut harness = harness(window);
        assert!(harness.query_by_label("Cart.cs").is_none());

        zoomed_into_shop(&mut harness);
        assert!(harness.query_by_label("Cart.cs").is_some());

        harness.get_by_label("All nodes").click();
        harness.run_steps(60);
        assert!(harness.query_by_label("Cart.cs").is_none());
    }

    #[test]
    fn opens_the_editor_at_the_source_location() {
        let (window, world) = window(|| Some(Ok(shop())));
        let mut harness = harness(window);
        zoomed_into_shop(&mut harness);

        harness.get_by_label("Cart.cs").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Open in editor").click();
        harness.run_steps(2);

        assert_eq!(
            world.launcher.0.borrow()[0].1,
            vec!["--goto", "/home/me/shop/shop/Cart.cs:1"]
        );
    }

    #[test]
    fn a_change_shows_in_the_status_and_its_diff_on_request() {
        let (window, world) = window(|| Some(Ok(shop())));
        world.diffs.send(Ok(Diff::parse(CHANGE))).unwrap();
        let mut harness = harness(window);

        assert!(harness.query_by_label("1 changed files").is_some());
        harness.get_by_label("Show diff").click();
        harness.run_steps(2);

        assert!(harness.query_by_label("+new").is_some());
    }

    #[test]
    fn a_new_diff_after_the_first_scans_the_repository_again() {
        let (window, world) = window(|| Some(Ok(shop())));
        world.diffs.send(Ok(Diff::default())).unwrap();
        let mut harness = harness(window);
        assert_eq!(world.scans.get(), 1);

        world.diffs.send(Ok(Diff::parse(CHANGE))).unwrap();
        harness.run_steps(2);

        assert_eq!(world.scans.get(), 2);
    }

    #[test]
    fn choosing_last_push_compares_with_it() {
        let (window, world) = window(|| Some(Ok(shop())));
        let mut harness = harness(window);

        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Compare with")
            .click();
        harness.run_steps(2);
        harness.get_by_label("Last push").click();
        harness.run_steps(2);

        assert_eq!(world.references.try_recv(), Ok(ReferenceCommit::LastPush));
    }

    #[test]
    fn a_saved_editor_is_remembered() {
        let (window, world) = window(|| Some(Ok(shop())));
        let mut harness = harness(window);

        harness.get_by_label("Editor...").click();
        harness.run_steps(2);
        harness.get_by_label_contains("Zed").click();
        harness.run_steps(2);
        harness.get_by_label("Save").click();
        harness.run_steps(2);

        assert_eq!(
            world
                .settings
                .0
                .borrow()
                .as_ref()
                .map(|editor| editor.name.as_str()),
            Some("Zed")
        );
    }
}
