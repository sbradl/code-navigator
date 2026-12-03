use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui::{
    Align2, Area, Button, CentralPanel, Frame, Id, Margin, Panel, Ui, Vec2, ViewportCommand,
};
use use_cases::{
    ChooseEditorUseCase, Editor, EditorSettings, ExportGraphUseCase, Graph, NodeId,
    OpenEditorUseCase, ProgramLauncher, Repository,
};

use crate::ScanResult;
use crate::change_feed::ChangeFeed;
use crate::comparison::Comparison;
use crate::diff_panel::DiffPanel;
use crate::editor_window::EditorWindow;
use crate::file_saver::FileSaver;
use crate::graph_renderer::GraphAction;
use crate::graph_view::GraphView;
use crate::scan::{GraphState, Scan};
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
    pub file_saver: Rc<dyn FileSaver>,
}

pub struct MainWindow {
    repository: Repository,
    scan: Scan,
    comparison: Comparison,
    view: GraphView,
    open_editor: OpenEditorUseCase,
    choose_editor: ChooseEditorUseCase,
    editor: Editor,
    editor_window: EditorWindow,
    file_saver: Rc<dyn FileSaver>,
    top_bar: TopBar,
    diff_panel: DiffPanel,
    message: Option<String>,
}

impl MainWindow {
    pub fn new(repository: Repository, services: Services) -> Self {
        let choose_editor = ChooseEditorUseCase::new(services.editor_settings);
        Self {
            repository,
            scan: Scan::start(services.scan),
            comparison: Comparison::new(services.changes),
            view: GraphView::default(),
            open_editor: OpenEditorUseCase::new(services.launcher),
            editor: choose_editor.current(),
            choose_editor,
            editor_window: EditorWindow::default(),
            file_saver: services.file_saver,
            top_bar: TopBar::default(),
            diff_panel: DiffPanel::default(),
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
            // the panel's colour without its margin, so the graph reaches the edges
            .frame(Frame::central_panel(&ui.style()).inner_margin(0))
            .show(ui, |ui| self.show_graph(ui))
            .inner;
        self.show_diff_button(ui);
        graph_actions
            .into_iter()
            .for_each(|action| self.handle_graph(action));
    }
}

impl MainWindow {
    /// Selection, restriction and diff filter stay on the nodes of the same names.
    fn receive_scan(&mut self) {
        let Some(previous) = self.scan.receive() else {
            return;
        };
        if let (GraphState::Done(old), Some(new)) = (&previous, self.scan.graph()) {
            let same = |nodes: &[NodeId]| same_nodes(old, new, nodes);
            self.view.renumber(same);
            self.diff_panel.renumber(same);
        }
        self.view.outdate();
    }

    fn receive_changes(&mut self) {
        if let Some(arrived) = self.comparison.receive() {
            if arrived.code_changed {
                self.scan.again();
            }
            self.view.outdate();
            self.diff_panel.refresh();
        }
    }

    fn show_top_bar(&mut self, ui: &mut Ui) -> Vec<TopBarAction> {
        let path = self.view.zoom_path(self.scan.graph());
        let status = self.status();
        let timings = format!("{}\n{}", self.scan.summary(), self.view.layout_timing());
        let busy = self.comparison.busy().or_else(|| self.scan.busy());
        let state = crate::top_bar::State {
            selected: self.view.selected().len(),
            restricted: self.view.restricted(),
            following_changes: self.view.following_changes(),
            timings: &timings,
            busy: busy.as_deref(),
            commits: self.comparison.commits(),
        };
        Panel::top("top bar")
            .frame(Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(12, 8)))
            .show(ui, |ui| self.top_bar.show(ui, &path, &status, state))
            .inner
    }

    fn status(&self) -> String {
        if let Some(message) = self.message.as_ref().or(self.comparison.error()) {
            return message.clone();
        }
        let changes = self.comparison.changes();
        match self.scan.took() {
            Some(took) => format!("{changes} · scanned in {:.1} s", took.as_secs_f32()),
            None => changes,
        }
    }

    fn handle_top_bar(&mut self, action: TopBarAction) {
        match action {
            TopBarAction::ZoomTo(node) => self.view.zoom_to(node),
            TopBarAction::Compare(reference) => self.comparison.compare_with(reference),
            TopBarAction::ShowDiff => self.show_diff_of(self.view.selected().to_vec()),
            TopBarAction::ShowAll => self.view.restrict(None),
            TopBarAction::ChooseEditor(below) => self.editor_window.open(&self.editor, below),
            TopBarAction::FollowChanges(following) => self.view.follow_changes(following),
        }
    }

    fn show_diff_panel(&mut self, ui: &mut Ui) {
        if !self.diff_panel.open {
            return;
        }
        let (graph, diff) = (self.scan.graph(), self.comparison.diff());
        let diff_panel = &mut self.diff_panel;
        let width = ui.available_width() * 0.4;
        Panel::right("diff")
            .default_size(width)
            .show(ui, |ui| diff_panel.show(ui, graph, diff));
    }

    /// Hides or shows the diff panel from the same spot, the bottom right corner;
    /// shown again, the panel holds all changes.
    fn show_diff_button(&mut self, ui: &Ui) {
        let label = match self.diff_panel.open {
            true => "Hide diff",
            false => "Show diff",
        };
        let clicked = Area::new(Id::unique("diff toggle"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-12.0, -12.0))
            // one size for both labels, so the button stays put
            .show(ui.ctx(), |ui| {
                ui.add_sized([90.0, 24.0], Button::new(label)).clicked()
            })
            .inner;
        match (clicked, self.diff_panel.open) {
            (true, true) => self.diff_panel.open = false,
            (true, false) => self.show_diff_of(Vec::new()),
            _ => {}
        }
    }

    /// The dropdown shows the file or folder holding the nodes' code.
    fn show_diff_of(&mut self, nodes: Vec<NodeId>) {
        let path = match self.scan.graph() {
            Some(graph) if !nodes.is_empty() => graph.shared_path(&nodes),
            _ => None,
        };
        self.diff_panel.show_nodes(nodes, path);
    }

    fn export_graph(&mut self) {
        if let Some(graph) = self.scan.graph() {
            let json = ExportGraphUseCase.handle(graph);
            self.message = self.file_saver.save("graph.json", &json).err();
        }
    }

    fn choose(&mut self, editor: Editor) {
        self.message = self.choose_editor.handle(&editor).err();
        self.editor = editor;
    }

    fn show_graph(&mut self, ui: &mut Ui) -> Vec<GraphAction> {
        match self.scan.graph() {
            Some(graph) => self.view.show(ui, graph, self.comparison.diff()),
            None => {
                self.scan.show_state(ui);
                Vec::new()
            }
        }
    }

    fn handle_graph(&mut self, action: GraphAction) {
        match action {
            GraphAction::Select { node, adding } => self.view.select(node, adding),
            GraphAction::ClearSelection => self.view.clear_selection(),
            GraphAction::ZoomTo(node) => self.view.zoom_to(Some(node)),
            GraphAction::OpenEditor(node) => self.open_editor_at(node),
            GraphAction::ShowDiff(node) => self.show_diff_of(vec![node]),
            GraphAction::RestrictTo(node) => self.view.restrict_to(node),
            GraphAction::ExportGraph => self.export_graph(),
        }
    }

    fn open_editor_at(&mut self, node: NodeId) {
        let Some(graph) = self.scan.graph() else {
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

/// The nodes of `new` with the names of `nodes` in `old`.
fn same_nodes(old: &Graph, new: &Graph, nodes: &[NodeId]) -> Vec<NodeId> {
    nodes
        .iter()
        .filter_map(|node| new.node_named(&old.names_to(*node)))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::mpsc::{self, Sender};

    use eframe::egui::Event;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use use_cases::{Commit, Diff, Node, PerNode, ReferenceCommit, ScanReport, SourceLocation};

    use super::*;
    use crate::change_feed::DiffResult;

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
    #[derive(Default)]
    struct SaverSpy(RefCell<Vec<(String, String)>>);

    impl FileSaver for SaverSpy {
        fn save(&self, suggested_name: &str, content: &str) -> Result<(), String> {
            self.0
                .borrow_mut()
                .push((suggested_name.to_string(), content.to_string()));
            Ok(())
        }
    }

    /// The diff the change feed delivers, with two recent commits.
    fn diff_result(reference: ReferenceCommit, diff: Diff) -> DiffResult {
        let commit = |hash: &str, message: &str| Commit {
            hash: hash.to_string(),
            date: "2026-11-30 14:02".to_string(),
            author: "Ada".to_string(),
            message: message.to_string(),
        };
        DiffResult {
            reference,
            diff: Ok(diff),
            commits: vec![
                commit("aaaa111", "Add the cart"),
                commit("bbbb222", "Fix billing"),
            ],
        }
    }

    struct World {
        launcher: Rc<LauncherSpy>,
        saver: Rc<SaverSpy>,
        settings: Rc<SettingsSpy>,
        scans: Rc<Cell<u32>>,
        diffs: Sender<DiffResult>,
        references: Receiver<ReferenceCommit>,
    }

    fn window(graph: impl Fn() -> Option<ScanResult> + 'static) -> (MainWindow, World) {
        let (diffs, diff_receiver) = mpsc::channel();
        let (reference, references) = mpsc::channel();
        let scans = Rc::new(Cell::new(0));
        let counted = scans.clone();
        let world = World {
            launcher: Rc::default(),
            saver: Rc::default(),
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
            file_saver: world.saver.clone(),
        };
        (
            MainWindow::new(Repository::new("/home/me/shop").unwrap(), services),
            world,
        )
    }

    /// shop > Cart.cs > Cart, and billing; shop depends on billing.
    fn shop() -> Graph {
        let node = |id: usize, name: &str| Node {
            id: NodeId(id),
            name: name.to_string(),
            ..Node::default()
        };
        let mut graph = Graph {
            nodes: PerNode(vec![
                node(0, "shop"),
                node(1, "billing"),
                node(2, "Cart.cs"),
            ]),
        };
        graph.nodes[NodeId(0)].children.push(NodeId(2));
        graph.nodes[NodeId(2)].parent = Some(NodeId(0));
        graph.nodes[NodeId(2)].location = Some(SourceLocation {
            file: "shop/Cart.cs".to_string(),
            line: 1,
            last_line: 9,
        });
        graph
    }

    const CHANGE: &str = "diff --git a/shop/Cart.cs b/shop/Cart.cs\n--- a/shop/Cart.cs\n+++ b/shop/Cart.cs\n@@ -2 +2 @@\n-old\n+new\n";

    fn harness(window: MainWindow) -> Harness<'static, MainWindow> {
        let mut harness = Harness::builder()
            // narrow enough that a top-level node of two stays closed on the whole graph
            .with_size(eframe::egui::vec2(960.0, 700.0))
            .build_eframe(|_cc| window);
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
        let (window, _world) = window(|| Some(Ok((shop(), ScanReport::default()))));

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
        let (window, _world) = window(|| Some(Ok((shop(), ScanReport::default()))));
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
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        let mut harness = harness(window);
        zoomed_into_shop(&mut harness);

        harness.get_by_label("Cart.cs").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Open in editor").click();
        harness.run_steps(2);

        assert_eq!(
            world.launcher.0.borrow()[0].1,
            vec![
                "--goto".to_string(),
                // Windows joins with a backslash
                format!(
                    "{}:1",
                    std::path::Path::new("/home/me/shop")
                        .join("shop/Cart.cs")
                        .display()
                )
            ]
        );
    }

    #[test]
    fn a_change_shows_in_the_status_and_in_the_diff_panel_from_the_start() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(CHANGE),
            ))
            .unwrap();

        let harness = harness(window);

        assert!(
            harness
                .query_by_label_contains("1 changed files · scanned in")
                .is_some()
        );
        assert!(harness.query_by_label("+new").is_some());
    }

    const TWO_CHANGES: &str = "diff --git a/shop/Cart.cs b/shop/Cart.cs\n--- a/shop/Cart.cs\n+++ b/shop/Cart.cs\n@@ -2 +2 @@\n-old\n+new\ndiff --git a/tools/x.cs b/tools/x.cs\n--- a/tools/x.cs\n+++ b/tools/x.cs\n@@ -1 +1 @@\n-a\n+b\n";

    #[test]
    fn the_diff_panel_narrows_to_the_chosen_file_or_folder() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(TWO_CHANGES),
            ))
            .unwrap();
        let mut harness = harness(window);
        assert!(harness.query_by_label("+b").is_some());

        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "File or folder")
            .click();
        harness.run_steps(2);
        harness.get_by_label("tools").click();
        harness.run_steps(2);

        assert!(harness.query_by_label("+b").is_some());
        assert!(harness.query_by_label("+new").is_none());
    }

    #[test]
    fn zoom_to_fit_fills_the_window_with_the_graph_shown() {
        let (mut harness, _world) = following_changes();
        zoom_far_out(&mut harness);
        assert!(harness.query_by_label("Cart.cs").is_none());

        harness.get_by_label("Zoom to fit").click();
        harness.run_steps(60);

        // following, the graph shown is shop alone, large enough to open
        assert!(harness.query_by_label("Cart.cs").is_some());
    }

    #[test]
    fn export_graph_saves_the_graph_as_json() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        let mut harness = harness(window);

        harness.get_by_label("Graph").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Export graph...").click();
        harness.run_steps(2);

        let saved = world.saver.0.borrow();
        assert_eq!(saved[0].0, "graph.json");
        assert!(saved[0].1.contains("\"path\": \"shop › Cart.cs\""));
    }

    #[test]
    fn show_only_this_and_changes_hides_the_other_nodes_until_show_all_nodes() {
        let (window, _world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        let mut harness = harness(window);

        harness.get_by_label("shop").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Show only this and changes").click();
        harness.run_steps(60);
        assert!(harness.query_by_label("billing").is_none());
        assert!(
            harness.query_by_label("Cart.cs").is_some(),
            "the view glides onto shop, which opens"
        );

        harness.get_by_label("Show all nodes").click();
        harness.run_steps(2);
        assert!(harness.query_by_label("billing").is_some());
    }

    #[test]
    fn a_new_diff_after_the_first_scans_the_repository_again() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(ReferenceCommit::LastCommit, Diff::default()))
            .unwrap();
        let mut harness = harness(window);
        assert_eq!(world.scans.get(), 1);

        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(CHANGE),
            ))
            .unwrap();
        harness.run_steps(2);

        assert_eq!(world.scans.get(), 2);
    }

    #[test]
    fn a_new_commit_with_the_same_diff_shows_in_the_commits_without_scanning_again() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        let older = diff_result(ReferenceCommit::LastPush, Diff::parse(CHANGE));
        world.diffs.send(older).unwrap();
        let mut harness = harness(window);

        let mut newer = diff_result(ReferenceCommit::LastPush, Diff::parse(CHANGE));
        newer.commits.insert(0, Commit::default());
        world.diffs.send(newer).unwrap();
        harness.run_steps(2);

        assert_eq!(harness.state().comparison.commits().len(), 3);
        assert_eq!(world.scans.get(), 1);
    }

    /// Following the changes of `CHANGE`, which touches Cart.cs in shop: on from the start.
    fn following_changes() -> (Harness<'static, MainWindow>, World) {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(CHANGE),
            ))
            .unwrap();
        let mut harness = harness(window);
        // the view glides there over several frames
        harness.run_steps(60);
        (harness, world)
    }

    fn zoom_far_out(harness: &mut Harness<'static, MainWindow>) {
        for _ in 0..5 {
            let middle = eframe::egui::pos2(400.0, 400.0);
            harness.input_mut().events.push(Event::PointerMoved(middle));
            harness.input_mut().events.push(Event::Zoom(0.5));
            harness.run_steps(2);
        }
    }

    #[test]
    fn following_changes_shows_only_the_changed_nodes_and_zooms_onto_them() {
        let (harness, _world) = following_changes();

        assert!(harness.query_by_label("billing").is_none());
        assert!(harness.query_by_label("Cart.cs").is_some());
    }

    #[test]
    fn following_changes_zooms_again_only_when_the_changes_change() {
        let (mut harness, world) = following_changes();
        zoom_far_out(&mut harness);
        harness.run_steps(60);
        assert!(
            harness.query_by_label("Cart.cs").is_none(),
            "the developer's zoom stays"
        );

        let another_change = CHANGE.replace("+new", "+newer");
        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(&another_change),
            ))
            .unwrap();
        harness.run_steps(60);

        assert!(harness.query_by_label("Cart.cs").is_some());
    }

    #[test]
    fn with_nothing_changed_following_shows_all_nodes() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(ReferenceCommit::LastCommit, Diff::default()))
            .unwrap();
        let mut harness = harness(window);
        harness.run_steps(2);

        assert!(harness.query_by_label("billing").is_some());
        assert!(harness.query_by_label("shop").is_some());
    }

    #[test]
    fn stopping_to_follow_changes_shows_all_nodes() {
        let (mut harness, _world) = following_changes();

        harness.get_by_label("Follow changes").click();
        harness.run_steps(2);

        assert!(harness.query_by_label("billing").is_some());
    }

    #[test]
    fn choosing_last_push_compares_with_it() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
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
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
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

    #[test]
    fn a_commit_of_the_last_week_picked_below_last_push_becomes_the_reference_commit() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(ReferenceCommit::LastCommit, Diff::default()))
            .unwrap();
        let mut harness = harness(window);
        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Compare with")
            .click();
        harness.run_steps(2);
        assert!(harness.query_by_label_contains("Add the cart").is_some());
        harness.get_by_label_contains("Fix billing").click();
        harness.run_steps(2);

        assert_eq!(
            world.references.try_recv(),
            Ok(ReferenceCommit::Specific("bbbb222".to_string()))
        );
        assert!(
            harness.query_by_value("bbbb222  Fix billing").is_some(),
            "the dropdown names the chosen commit"
        );
    }

    /// The dropdown open, `text` typed into its field.
    fn typed_in_the_commit_field(text: &str) -> (Harness<'static, MainWindow>, World) {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(ReferenceCommit::LastCommit, Diff::default()))
            .unwrap();
        let mut harness = harness(window);
        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Compare with")
            .click();
        harness.run_steps(2);
        let field = eframe::egui::accesskit::Role::TextInput;
        harness.get_by_role(field).focus();
        harness.run_steps(2);
        harness.get_by_role(field).type_text(text);
        harness.run_steps(2);
        (harness, world)
    }

    #[test]
    fn the_field_in_the_dropdown_filters_the_commits() {
        let (harness, _world) = typed_in_the_commit_field("billing");

        assert!(harness.query_by_label_contains("Add the cart").is_none());
        assert!(harness.query_by_label_contains("Fix billing").is_some());
    }

    #[test]
    fn a_commit_hash_typed_in_the_dropdown_becomes_the_reference_commit() {
        let (mut harness, world) = typed_in_the_commit_field("abc1234");

        harness.get_by_label("Apply").click();
        harness.run_steps(2);

        assert_eq!(
            world.references.try_recv(),
            Ok(ReferenceCommit::Specific("abc1234".to_string()))
        );
        assert!(harness.query_by_value("abc1234").is_some());
    }

    #[test]
    fn hiding_the_diff_leaves_a_button_that_shows_it_again() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(CHANGE),
            ))
            .unwrap();
        let mut harness = harness(window);
        assert!(harness.query_by_label("Show diff").is_none());

        harness.get_by_label("Hide diff").click();
        harness.run_steps(2);
        assert!(harness.query_by_label("+new").is_none());
        harness.get_by_label("Show diff").click();
        harness.run_steps(2);

        assert!(harness.query_by_label("+new").is_some());
        assert!(harness.query_by_label("Hide diff").is_some());
    }

    #[test]
    fn show_diff_of_a_node_chooses_its_file_in_the_dropdown() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(
                ReferenceCommit::LastCommit,
                Diff::parse(TWO_CHANGES),
            ))
            .unwrap();
        let mut harness = harness(window);
        // following the changes, the view glides onto them
        harness.run_steps(60);

        harness.get_by_label("Cart.cs").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Show diff").click();
        harness.run_steps(2);

        let dropdown = harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "File or folder");
        assert_eq!(dropdown.value().as_deref(), Some("shop/Cart.cs"));
        assert!(harness.query_by_label("+b").is_none());
    }

    #[test]
    fn choosing_a_reference_commit_shows_progress_until_its_diff_arrives_without_scanning_again() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send(diff_result(ReferenceCommit::LastCommit, Diff::default()))
            .unwrap();
        let mut harness = harness(window);
        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Compare with")
            .click();
        harness.run_steps(2);
        harness.get_by_label("Last push").click();
        harness.run_steps(2);
        assert!(
            harness
                .query_by_label("Comparing with the last push...")
                .is_some()
        );

        world
            .diffs
            .send(diff_result(ReferenceCommit::LastPush, Diff::parse(CHANGE)))
            .unwrap();
        harness.run_steps(2);

        assert!(
            harness
                .query_by_label("Comparing with the last push...")
                .is_none()
        );
        assert!(harness.query_by_label("+new").is_some());
        assert_eq!(world.scans.get(), 1);
    }
}
