use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui::{CentralPanel, Panel, Ui, ViewportCommand};
use use_cases::{
    ChooseEditorUseCase, Commit, CommitHistory, Diff, Editor, EditorSettings, ExportGraphUseCase,
    Graph, ListRecentCommitsUseCase, NodeId, OpenEditorUseCase, ProgramLauncher, ReferenceCommit,
    Repository, RingLayout, ScanReport, ShowGraphUseCase,
};

use crate::ScanResult;
use crate::change_feed::ChangeFeed;
use crate::diff_panel::DiffPanel;
use crate::editor_window::EditorWindow;
use crate::file_saver::FileSaver;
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
    pub file_saver: Rc<dyn FileSaver>,
    pub commit_history: Rc<dyn CommitHistory>,
}

pub struct MainWindow {
    repository: Repository,
    scan: Box<dyn Fn() -> Receiver<ScanResult>>,
    scanning: Option<(Receiver<ScanResult>, Instant)>,
    scan_took: Option<Duration>,
    /// How long each step of the last scan took.
    scan_report: ScanReport,
    layout_took: Duration,
    rescan_wanted: bool,
    changes: ChangeFeed,
    graph: GraphState,
    diff: Option<Diff>,
    diff_error: Option<String>,
    /// The reference commit of the diff shown.
    reference: ReferenceCommit,
    /// The reference commit chosen, until its diff arrives.
    comparing: Option<ReferenceCommit>,
    selected: Vec<NodeId>,
    /// The nodes shown besides the changed ones; `None` shows all.
    restriction: Option<Vec<NodeId>>,
    renderer: Option<GraphRenderer>,
    /// The graph, diff or restriction changed since the renderer last got a view model.
    outdated: bool,
    show_graph: ShowGraphUseCase,
    open_editor: OpenEditorUseCase,
    choose_editor: ChooseEditorUseCase,
    editor: Editor,
    editor_window: EditorWindow,
    file_saver: Rc<dyn FileSaver>,
    list_commits: ListRecentCommitsUseCase,
    commits: Vec<Commit>,
    top_bar: TopBar,
    diff_panel: DiffPanel,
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
            scanning: Some(((services.scan)(), Instant::now())),
            scan: services.scan,
            scan_took: None,
            scan_report: ScanReport::default(),
            layout_took: Duration::ZERO,
            rescan_wanted: false,
            changes: services.changes,
            graph: GraphState::Scanning,
            diff: None,
            diff_error: None,
            reference: ReferenceCommit::default(),
            comparing: None,
            selected: Vec::new(),
            restriction: None,
            renderer: None,
            outdated: true,
            show_graph: ShowGraphUseCase::new(Rc::new(RingLayout)),
            open_editor: OpenEditorUseCase::new(services.launcher),
            editor: choose_editor.current(),
            choose_editor,
            editor_window: EditorWindow::default(),
            file_saver: services.file_saver,
            list_commits: ListRecentCommitsUseCase::new(services.commit_history),
            commits: Vec::new(),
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
            .show(ui, |ui| self.show_graph(ui))
            .inner;
        graph_actions
            .into_iter()
            .for_each(|action| self.handle_graph(action));
    }
}

impl MainWindow {
    fn receive_scan(&mut self) {
        let Some((receiver, started)) = &self.scanning else {
            return;
        };
        let Ok(result) = receiver.try_recv() else {
            return;
        };
        self.scan_took = Some(started.elapsed());
        self.scanning = None;
        match result {
            Ok((graph, report)) => {
                self.scan_report = report;
                self.replace_graph(graph);
            }
            Err(message) => self.graph = GraphState::Failed(message),
        }
        if std::mem::take(&mut self.rescan_wanted) {
            self.rescan();
        }
    }

    /// Selection, restriction and diff filter stay on the nodes of the same names.
    fn replace_graph(&mut self, graph: Graph) {
        if let GraphState::Done(old) = &self.graph {
            let same = |nodes: &[NodeId]| same_nodes(old, &graph, nodes);
            self.selected = same_nodes(old, &graph, &self.selected);
            self.restriction = self.restriction.as_deref().map(same);
            self.diff_panel.renumber(same);
        }
        self.graph = GraphState::Done(graph);
        self.outdated = true;
    }

    /// A new diff against the same reference commit means code changed: the nodes may have changed too.
    fn receive_changes(&mut self) {
        while let Ok((reference, result)) = self.changes.diffs.try_recv() {
            let same_reference = reference == self.reference;
            self.reference = reference;
            if self.comparing.as_ref() == Some(&self.reference) {
                self.comparing = None;
            }
            match result {
                Ok(diff) => {
                    if self.diff.replace(diff).is_some() && same_reference {
                        self.rescan();
                    }
                    self.diff_error = None;
                }
                Err(error) => self.diff_error = Some(error),
            }
            self.outdated = true;
            self.diff_panel.refresh();
            // a commit changes the diff too, so the list stays current
            self.commits = self.list_commits.handle();
        }
    }

    fn rescan(&mut self) {
        match self.scanning {
            Some(_) => self.rescan_wanted = true,
            None => self.scanning = Some(((self.scan)(), Instant::now())),
        }
    }

    fn show_top_bar(&mut self, ui: &mut Ui) -> Vec<TopBarAction> {
        let path = self.zoom_path();
        let status = self.status();
        let timings = self.timings();
        let busy = self.busy();
        let state = crate::top_bar::State {
            selected: self.selected.len(),
            restricted: self.restriction.is_some(),
            diff_shown: self.diff_panel.open,
            timings: &timings,
            busy: busy.as_deref(),
            commits: &self.commits,
        };
        Panel::top("top bar")
            .show(ui, |ui| self.top_bar.show(ui, &path, &status, state))
            .inner
    }

    /// Where the middle of the view is.
    fn zoom_path(&self) -> Vec<(NodeId, String)> {
        match (&self.graph, &self.renderer) {
            (GraphState::Done(graph), Some(renderer)) => renderer
                .location()
                .iter()
                .map(|node| (*node, graph.nodes[*node].name.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Why the scan or the window is slow.
    fn timings(&self) -> String {
        let layout = format!(
            "Laying out the graph: {:.1} s",
            self.layout_took.as_secs_f32()
        );
        format!("{}\n{layout}", self.scan_report.summary())
    }

    /// Something the developer waits for, like a comparison or a scan.
    fn busy(&self) -> Option<String> {
        if let Some(reference) = &self.comparing {
            return Some(format!("Comparing with {}...", reference_name(reference)));
        }
        let rescanning = self.scanning.is_some() && matches!(self.graph, GraphState::Done(_));
        rescanning.then(|| "Scanning again...".to_string())
    }

    fn status(&self) -> String {
        if let Some(message) = self.message.as_ref().or(self.diff_error.as_ref()) {
            return message.clone();
        }
        let changes = match &self.diff {
            Some(diff) => format!("{} changed files", diff.files.len()),
            None => "Looking for changes...".to_string(),
        };
        match self.scan_took {
            Some(took) => format!("{changes} · scanned in {:.1} s", took.as_secs_f32()),
            None => changes,
        }
    }

    fn handle_top_bar(&mut self, action: TopBarAction) {
        match action {
            TopBarAction::ZoomTo(node) => self.zoom_to(node),
            TopBarAction::Compare(reference) => {
                self.comparing = Some(reference.clone());
                // a send error only means the change feed is gone
                let _ = self.changes.reference.send(reference);
            }
            TopBarAction::ShowDiff => self.show_diff_of(self.selected.clone()),
            TopBarAction::HideDiff => self.diff_panel.open = false,
            TopBarAction::ShowAll => self.restrict(None),
            TopBarAction::ChooseEditor => self.editor_window.open(&self.editor),
            TopBarAction::ExportGraph => self.export_graph(),
        }
    }

    fn show_diff_panel(&mut self, ui: &mut Ui) {
        if !self.diff_panel.open {
            return;
        }
        let graph = match &self.graph {
            GraphState::Done(graph) => Some(graph),
            _ => None,
        };
        let (diff_panel, diff) = (&mut self.diff_panel, self.diff.as_ref());
        let width = ui.available_width() * 0.4;
        Panel::right("diff")
            .default_size(width)
            .show(ui, |ui| diff_panel.show(ui, graph, diff));
    }

    /// The dropdown shows the file or folder holding the nodes' code.
    fn show_diff_of(&mut self, nodes: Vec<NodeId>) {
        let path = match &self.graph {
            GraphState::Done(graph) if !nodes.is_empty() => graph.shared_path(&nodes),
            _ => None,
        };
        self.diff_panel.show_nodes(nodes, path);
    }

    fn export_graph(&mut self) {
        if let GraphState::Done(graph) = &self.graph {
            let json = ExportGraphUseCase.handle(graph);
            self.message = self.file_saver.save("graph.json", &json).err();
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
            let diff = self.diff.clone().unwrap_or_default();
            let started = Instant::now();
            let view_model = self
                .show_graph
                .handle(graph, &diff, self.restriction.as_deref());
            self.layout_took = started.elapsed();
            match &mut self.renderer {
                Some(renderer) => renderer.replace(view_model),
                None => self.renderer = Some(GraphRenderer::new(view_model)),
            }
        }
        let show_graph = &self.show_graph;
        let dependencies = |shown: &[NodeId]| show_graph.dependencies(graph, shown);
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
            GraphAction::RestrictTo(node) => {
                self.restrict(Some(self.with_selected(node)));
                self.zoom_to(Some(node));
            }
        }
    }

    /// The node, and the selected nodes when it is one of them.
    fn with_selected(&self, node: NodeId) -> Vec<NodeId> {
        match self.selected.contains(&node) {
            true => self.selected.clone(),
            false => vec![node],
        }
    }

    fn restrict(&mut self, nodes: Option<Vec<NodeId>>) {
        self.restriction = nodes;
        self.outdated = true;
    }

    fn zoom_to(&mut self, node: Option<NodeId>) {
        if let Some(renderer) = &mut self.renderer {
            renderer.zoom_to(node);
        }
    }

    fn open_editor_at(&mut self, node: NodeId) {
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

/// The nodes of `new` with the names of `nodes` in `old`.
fn same_nodes(old: &Graph, new: &Graph, nodes: &[NodeId]) -> Vec<NodeId> {
    nodes
        .iter()
        .filter_map(|node| new.node_named(&old.names_to(*node)))
        .collect()
}

fn reference_name(reference: &ReferenceCommit) -> String {
    match reference {
        ReferenceCommit::LastCommit => "the last commit".to_string(),
        ReferenceCommit::LastPush => "the last push".to_string(),
        ReferenceCommit::Specific(commit) => commit.get(..7).unwrap_or(commit).to_string(),
    }
}

fn toggle(selected: &mut Vec<NodeId>, node: NodeId) {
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
    use use_cases::{Node, PerNode, SourceLocation};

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

    struct CommitsStub;

    impl CommitHistory for CommitsStub {
        fn recent_commits(&self) -> Result<Vec<Commit>, String> {
            let commit = |hash: &str, message: &str| Commit {
                hash: hash.to_string(),
                date: "2026-11-30 14:02".to_string(),
                author: "Ada".to_string(),
                message: message.to_string(),
            };
            Ok(vec![
                commit("aaaa111", "Add the cart"),
                commit("bbbb222", "Fix billing"),
            ])
        }
    }

    struct World {
        launcher: Rc<LauncherSpy>,
        saver: Rc<SaverSpy>,
        settings: Rc<SettingsSpy>,
        scans: Rc<Cell<u32>>,
        diffs: Sender<crate::change_feed::Comparison>,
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
            commit_history: Rc::new(CommitsStub),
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
            .with_size(eframe::egui::vec2(1000.0, 700.0))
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
            vec!["--goto", "/home/me/shop/shop/Cart.cs:1"]
        );
    }

    #[test]
    fn a_change_shows_in_the_status_and_in_the_diff_panel_from_the_start() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send((ReferenceCommit::LastCommit, Ok(Diff::parse(CHANGE))))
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
            .send((ReferenceCommit::LastCommit, Ok(Diff::parse(TWO_CHANGES))))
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
    fn export_graph_saves_the_graph_as_json() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        let mut harness = harness(window);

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
            .send((ReferenceCommit::LastCommit, Ok(Diff::default())))
            .unwrap();
        let mut harness = harness(window);
        assert_eq!(world.scans.get(), 1);

        world
            .diffs
            .send((ReferenceCommit::LastCommit, Ok(Diff::parse(CHANGE))))
            .unwrap();
        harness.run_steps(2);

        assert_eq!(world.scans.get(), 2);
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
    fn a_commit_of_the_last_week_picked_by_filter_becomes_the_reference_commit() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send((ReferenceCommit::LastCommit, Ok(Diff::default())))
            .unwrap();
        let mut harness = harness(window);
        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Compare with")
            .click();
        harness.run_steps(2);
        harness.get_by_label("Specific commit").click();
        harness.run_steps(2);

        harness
            .get_by_role(eframe::egui::accesskit::Role::TextInput)
            .focus();
        harness.run_steps(2);
        harness
            .get_by_role(eframe::egui::accesskit::Role::TextInput)
            .type_text("billing");
        harness.run_steps(2);
        harness
            .get_by_role_and_label(eframe::egui::accesskit::Role::ComboBox, "Commit")
            .click();
        harness.run_steps(2);
        assert!(harness.query_by_label_contains("Add the cart").is_none());
        harness.get_by_label_contains("Fix billing").click();
        harness.run_steps(2);

        assert_eq!(
            world.references.try_recv(),
            Ok(ReferenceCommit::Specific("bbbb222".to_string()))
        );
    }

    #[test]
    fn show_diff_of_a_node_chooses_its_file_in_the_dropdown() {
        let (window, world) = window(|| Some(Ok((shop(), ScanReport::default()))));
        world
            .diffs
            .send((ReferenceCommit::LastCommit, Ok(Diff::parse(TWO_CHANGES))))
            .unwrap();
        let mut harness = harness(window);
        harness.get_by_label("shop").click_secondary();
        harness.run_steps(2);
        harness.get_by_label("Zoom to").click();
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
            .send((ReferenceCommit::LastCommit, Ok(Diff::default())))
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
            .send((ReferenceCommit::LastPush, Ok(Diff::parse(CHANGE))))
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
