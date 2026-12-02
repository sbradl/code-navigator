//! How long frames take, up to the triangles for the graphics card, while zooming through a large repository.
//! Run with `mise run zoom-performance`; ignored in the normal test run, as timings need a release build.

use std::rc::Rc;
use std::time::{Duration, Instant};

use eframe::egui::{Event, Pos2, vec2};
use egui_kittest::Harness;
use use_cases::{Dependency, Diff, Graph, Node, NodeId, PerNode, RingLayout, ShowGraphUseCase};

use crate::graph_renderer::GraphRenderer;

const VIEW: (f32, f32) = (1600.0, 1000.0);

/// Folders of folders of files of types: `widths` per level, each type using `uses` others.
fn large_repository(widths: &[usize], uses: usize) -> Graph {
    let mut nodes = Vec::new();
    add_level(&mut nodes, None, widths);
    let types: Vec<NodeId> = nodes
        .iter()
        .filter(|node: &&Node| node.children.is_empty())
        .map(|node| node.id)
        .collect();
    let mut random = 12345u64;
    for node in &types {
        for _ in 0..uses {
            // a fixed linear congruential sequence, so every run measures the same graph
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let target = types[(random >> 33) as usize % types.len()];
            nodes[node.0].dependencies.push(Dependency {
                target,
                count: 1 + (random >> 60) as usize,
                reasons: Vec::new(),
            });
        }
    }
    Graph {
        nodes: PerNode(nodes),
    }
}

fn add_level(nodes: &mut Vec<Node>, parent: Option<NodeId>, widths: &[usize]) {
    let Some((width, deeper)) = widths.split_first() else {
        return;
    };
    for index in 0..*width {
        let id = NodeId(nodes.len());
        nodes.push(Node {
            id,
            name: format!("node_{}_{index}", id.0),
            parent,
            ..Node::default()
        });
        if let Some(parent) = parent {
            nodes[parent.0].children.push(id);
        }
        add_level(nodes, Some(id), deeper);
    }
}

struct Timings(Vec<Duration>);

impl Timings {
    fn report(&self, what: &str) {
        let mut sorted = self.0.clone();
        sorted.sort();
        let average = sorted.iter().sum::<Duration>() / sorted.len() as u32;
        let percentile_95 = sorted[sorted.len() * 95 / 100];
        let worst = sorted.last().unwrap();
        println!(
            "{what}: {} frames, average {average:.1?}, 95% {percentile_95:.1?}, worst {worst:.1?}",
            sorted.len()
        );
    }
}

/// Zooms in on `toward` step by step, then back out, timing every frame.
fn zoom_through(graph: Graph, toward: Pos2) -> Timings {
    let graph = Rc::new(graph);
    let show_graph = Rc::new(ShowGraphUseCase::new(Rc::new(RingLayout)));
    let started = Instant::now();
    let view_model = show_graph.handle(&graph, &Diff::default(), None);
    println!(
        "laying out {} nodes: {:.1?}",
        graph.nodes.len(),
        started.elapsed()
    );
    let mut renderer = GraphRenderer::new(view_model);
    let mut harness = Harness::builder()
        .with_size(vec2(VIEW.0, VIEW.1))
        .build_ui(move |ui| {
            let dependencies = |shown: &[NodeId]| show_graph.dependencies(&graph, shown);
            renderer.show(ui, &[], &dependencies);
        });
    harness.run_steps(2);
    let mut timings = Vec::new();
    for zoom in (0..120).map(|_| 1.08).chain((0..120).map(|_| 1.0 / 1.08)) {
        harness.input_mut().events.push(Event::PointerMoved(toward));
        harness.input_mut().events.push(Event::Zoom(zoom));
        let started = Instant::now();
        harness.step();
        // the window turns the shapes into triangles every frame too
        let shapes = harness.output().shapes.clone();
        harness.ctx.tessellate(shapes, 1.0);
        timings.push(started.elapsed());
    }
    Timings(timings)
}

#[test]
#[ignore = "timing; run with mise run zoom-performance"]
fn zooming_through_a_large_repository() {
    // 10 · 10 · 10 · 10 = 10,000 types in 1,110 folders and files, 50,000 dependencies
    let graph = large_repository(&[10, 10, 10, 10], 5);
    zoom_through(graph, Pos2::new(VIEW.0 * 0.45, VIEW.1 * 0.4)).report("large repository");
}

#[test]
#[ignore = "timing; run with mise run zoom-performance"]
fn zooming_through_a_wide_repository() {
    // many top-level nodes: 200 · 30 = 6,000 files, 30,000 dependencies
    let graph = large_repository(&[200, 30], 5);
    zoom_through(graph, Pos2::new(VIEW.0 * 0.5, VIEW.1 * 0.5)).report("wide repository");
}
