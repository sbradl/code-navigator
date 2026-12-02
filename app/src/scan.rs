use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui::Ui;
use use_cases::{Graph, ScanReport};

use crate::ScanResult;

/// Scans the repository in the background, again when asked, and keeps the graph of the last scan.
pub struct Scan {
    start: Box<dyn Fn() -> Receiver<ScanResult>>,
    running: Option<(Receiver<ScanResult>, Instant)>,
    took: Option<Duration>,
    /// How long each step of the last scan took.
    report: ScanReport,
    rescan_wanted: bool,
    graph: GraphState,
}

pub enum GraphState {
    Scanning,
    Done(Graph),
    Failed(String),
}

impl Scan {
    pub fn start(start: Box<dyn Fn() -> Receiver<ScanResult>>) -> Self {
        Self {
            running: Some((start(), Instant::now())),
            start,
            took: None,
            report: ScanReport::default(),
            rescan_wanted: false,
            graph: GraphState::Scanning,
        }
    }

    /// The graph state the arrived scan replaced; `None` while no scan arrived.
    pub fn receive(&mut self) -> Option<GraphState> {
        let result = self.finished()?;
        let previous = match result {
            Ok((graph, report)) => {
                self.report = report;
                std::mem::replace(&mut self.graph, GraphState::Done(graph))
            }
            Err(message) => std::mem::replace(&mut self.graph, GraphState::Failed(message)),
        };
        if std::mem::take(&mut self.rescan_wanted) {
            self.again();
        }
        Some(previous)
    }

    fn finished(&mut self) -> Option<ScanResult> {
        let (receiver, started) = self.running.as_ref()?;
        let result = receiver.try_recv().ok()?;
        self.took = Some(started.elapsed());
        self.running = None;
        Some(result)
    }

    /// A scan already running is followed by another one.
    pub fn again(&mut self) {
        match self.running {
            Some(_) => self.rescan_wanted = true,
            None => self.running = Some(((self.start)(), Instant::now())),
        }
    }

    pub fn graph(&self) -> Option<&Graph> {
        match &self.graph {
            GraphState::Done(graph) => Some(graph),
            _ => None,
        }
    }

    pub fn took(&self) -> Option<Duration> {
        self.took
    }

    pub fn summary(&self) -> String {
        self.report.summary()
    }

    /// Scanning again while the graph of the last scan is shown.
    pub fn busy(&self) -> Option<String> {
        let rescanning = self.running.is_some() && self.graph().is_some();
        rescanning.then(|| "Scanning again...".to_string())
    }

    /// Shown instead of the graph while there is none.
    pub fn show_state(&self, ui: &mut Ui) {
        match &self.graph {
            GraphState::Failed(message) => {
                ui.label(format!("Scan failed: {message}"));
            }
            _ => {
                ui.label("Scanning...");
            }
        }
    }
}
