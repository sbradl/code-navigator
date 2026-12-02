//! Renders the screenshots in the README from a made-up demo repository.
//! Run with `mise run readme-screenshots`; ignored in the normal test run.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use use_cases::Repository;

use crate::{MainWindow, services_for};

const SIZE: (f32, f32) = (1600.0, 1000.0);

/// 10 areas of 10 parts of 10 files of 10 classes, each class using 5 others;
/// three commits that change a few files, and two files changed since.
fn demo_repository() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/demo-repository");
    let _ = std::fs::remove_dir_all(&root);
    write_files(&root);
    git(&root, &["init", "-q"]);
    commit(&root, "Add the demo repository");
    for (round, files) in [
        [
            "area_1/part_2/file_3",
            "area_1/part_2/file_4",
            "area_4/part_0/file_9",
        ]
        .as_slice(),
        &["area_7/part_5/file_5", "area_2/part_8/file_1"],
        &[
            "area_0/part_0/file_0",
            "area_9/part_9/file_9",
            "area_5/part_3/file_2",
        ],
    ]
    .into_iter()
    .enumerate()
    {
        files.iter().for_each(|file| change(&root, file, round));
        commit(&root, &format!("Change {}", files.join(", ")));
    }
    ["area_3/part_6/file_7", "area_8/part_1/file_0"]
        .iter()
        .for_each(|file| change(&root, file, 9));
    root
}

fn write_files(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    std::fs::write(root.join("package.json"), r#"{"name": "demo"}"#).unwrap();
    let mut random = 12345u64;
    let mut next = move |below: usize| {
        // a fixed sequence, so every run draws the same repository
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        (random >> 33) as usize % below
    };
    for file in 0..1000 {
        let path = root.join(format!("src/{}.ts", file_path(file)));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let classes: String = (0..10)
            .map(|class| {
                let uses: String = (0..5)
                    .map(|use_| format!("  use{use_}: {};\n", class_name(next(10_000))))
                    .collect();
                format!(
                    "export class {} {{\n{uses}}}\n\n",
                    class_name(file * 10 + class)
                )
            })
            .collect();
        std::fs::write(path, classes).unwrap();
    }
}

fn file_path(file: usize) -> String {
    format!(
        "area_{}/part_{}/file_{}",
        file / 100,
        file / 10 % 10,
        file % 10
    )
}

fn class_name(class: usize) -> String {
    let file = class / 10;
    format!(
        "C{}_{}_{}_{}",
        file / 100,
        file / 10 % 10,
        file % 10,
        class % 10
    )
}

/// Adds a field to the first class of the file.
fn change(root: &Path, file: &str, round: usize) {
    let path = root.join(format!("src/{file}.ts"));
    let code = std::fs::read_to_string(&path).unwrap();
    let changed = code.replacen("  use0:", &format!("  changed{round}: string;\n  use0:"), 1);
    std::fs::write(path, changed).unwrap();
}

fn commit(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "-c",
            "user.name=Demo",
            "-c",
            "user.email=demo@example.invalid",
            "commit",
            "-qm",
            message,
        ],
    );
}

fn git(root: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .current_dir(root)
        .args(arguments)
        .status()
        .unwrap();
    assert!(status.success(), "git {arguments:?}");
}

/// The window on the demo repository, once scanned and compared.
fn window_on(root: &Path) -> Harness<'static, MainWindow> {
    let path = root.to_str().unwrap().to_string();
    let repository = Repository::new(&path).unwrap();
    let window = MainWindow::new(repository, services_for(path));
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(SIZE.0, SIZE.1))
        .wgpu()
        .with_render_cursor(false)
        .build_eframe(|_| window);
    let started = Instant::now();
    while harness.query_by_label_contains("changed files").is_none() {
        assert!(started.elapsed() < Duration::from_secs(30), "scan and diff");
        harness.step();
        std::thread::sleep(Duration::from_millis(20));
    }
    // the view glides over many frames
    harness.run_steps(120);
    harness
}

fn save(harness: &mut Harness<'static, MainWindow>, name: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/images");
    std::fs::create_dir_all(&folder).unwrap();
    harness.render().unwrap().save(folder.join(name)).unwrap();
}

#[test]
#[ignore = "renders the README screenshots; run with mise run readme-screenshots"]
fn readme_screenshots() {
    let mut harness = window_on(&demo_repository());
    save(&mut harness, "follow-changes.png");

    harness.get_by_label("Follow changes").click();
    harness.run_steps(2);
    harness.get_by_label("Zoom to fit").click();
    harness.run_steps(120);
    save(&mut harness, "whole-graph.png");

    harness.get_by_label("area_4").click_secondary();
    harness.run_steps(2);
    harness.get_by_label("Zoom to").click();
    harness.run_steps(120);
    harness.get_by_label("part_0").click();
    harness.run_steps(4);
    save(&mut harness, "zoomed-in.png");

    harness
        .get_by_role_and_label(Role::ComboBox, "Compare with")
        .click();
    harness.run_steps(4);
    save(&mut harness, "reference-commit.png");
}
