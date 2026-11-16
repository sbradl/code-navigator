# End-to-end UI tests for an egui/eframe app with native rfd dialogs

Researched 2026-11-16. Versions examined are the ones in the local Cargo registry and on crates.io on that date: egui/eframe/egui-winit 0.37.0, egui_kittest 0.37.0, kittest 0.5.0, rfd 0.15.4, accesskit_winit 0.34.2, accesskit_unix 0.24.1.

## Abstract

Four approaches were examined:

1. **egui_kittest (official, in-process).** egui's own testing crate, built on kittest, which is based on AccessKit. `Harness::new_eframe(|cc| MyApp::new(cc))` (feature `eframe`) runs a real `eframe::App` frame by frame, with no OS window and no winit event loop. Tests find widgets by label, role or value in the AccessKit tree and can click, type and press keys. Image snapshots are optional (features `wgpu` + `snapshot`). The **window title is not in that tree**: egui creates the AccessKit root node as `Role::Window` with no label. A title the app sets while running shows up as `ViewportCommand::Title(..)` in `harness.output().viewport_output[ROOT].commands`. A title set only in `NativeOptions` before `run_native` never reaches the harness. The harness acts only on `InnerSize` and `Screenshot` commands, so a `Close` command is not acted on. Tests can still read it from the output.
2. **The rfd dialogs themselves.** rfd has no test, mock or injection hook. `FileDialog::pick_folder()` returns `Option<PathBuf>` (`None` on cancel), and `MessageDialog::show()` returns a `MessageDialogResult`. On Linux the default `xdg-portal` backend talks D-Bus to an XDG Desktop Portal. If that fails, it runs the `zenity` program (`Command::new("zenity")`). Message dialogs on that backend always go through `zenity`. On Windows rfd uses COM `IFileOpenDialog` and `MessageBoxW`/`TaskDialogIndirect`. The sources say nothing about driving these dialogs from a test. The only places a test can step in are the app's own code around the call and the external programs.
3. **Linux OS-level: Xvfb + xdotool, or AT-SPI.** Xvfb is "an X server that can run on machines with no display hardware". xdotool can find a window by its title (`search --name`, `getwindowname`) and send keys through X11's XTEST. It does not mention Wayland. eframe enables AccessKit by default. On Unix, AccessKit exposes the egui tree over AT-SPI (D-Bus), which libatspi/pyatspi2 clients can read.
4. **Windows OS-level: UI Automation / WinAppDriver.** eframe's AccessKit adapter exposes the tree through the platform-native accessibility API. Microsoft states that UI Automation "allows automated test scripts to interact with the UI". WinAppDriver is a "Selenium-like" UI Automation service for Win32 and other apps "on Windows 10 PCs" and needs Developer Mode. Its README shows no release version or date and makes no statement about maintenance or about running without an interactive desktop.

First-hand sources fell short on these points:
- No owner documents a way to test or fake rfd dialogs.
- egui's docs do not say how to check the window title or multiple native viewports in a harness.
- egui's CI runs its kittest tests only on macOS "with an actual GPU". No owner documents a headless Linux or Windows CI recipe for kittest snapshots, AT-SPI or WinAppDriver.
- rfd's own docs contradict its source on message dialogs under the portal backend.

## Question

How can automated end-to-end tests drive the UI of a Rust desktop app built with egui + eframe (wgpu renderer)? The app gets its folder-selection dialog from `rfd` (OS-native, XDG portal on Linux) and will show a message box. Sub-questions:

- (a) Driving and checking egui windows/viewports and their content, including the window title.
- (b) Handling, replacing or driving the native folder dialog and message box in tests.
- (c) Running headless on Linux and Windows CI.

Why: the acceptance criterion to cover is "I open the app and it immediately asks me to select a repository". After a folder is selected, the main window opens with the repository path as its title. On cancel, the app closes.

## Method

- **First-hand sources only:**
  - Crate source and READMEs read locally: egui, eframe, egui-winit, rfd, accesskit_winit and accesskit_unix from `~/.cargo/registry`; egui_kittest 0.37.0 and kittest 0.5.0 downloaded from crates.io.
  - docs.rs page of egui_kittest.
  - egui's GitHub Actions workflow `rust.yml`.
  - Xvfb man page (X.Org).
  - xdotool man page (Ubuntu manpages, packaged from upstream).
  - AT-SPI architecture page (GNOME at-spi2-core devel docs).
  - Microsoft Learn UI Automation overview.
  - WinAppDriver README on GitHub (Microsoft).
- Nothing was built or run.
- Size: four approaches.

## Findings

### 1. egui_kittest: in-process tests of the eframe app

**What it is.**
- "Ui testing library for egui, based on kittest (an AccessKit based testing library)" ([egui_kittest README](https://github.com/emilk/egui/tree/main/crates/egui_kittest)).
- kittest calls itself "inspired by Testing Library" and works "with any GUI framework that supports AccessKit". It lists egui_kittest as the "Official integration for egui" ([kittest README](https://github.com/rerun-io/kittest)).
- Version 0.37.0 matches egui/eframe 0.37.0.

**Feature flags** (egui_kittest `Cargo.toml`):

| Feature | What it adds |
| --- | --- |
| `eframe` | `dep:eframe` and `eframe/accesskit` |
| `wgpu` | A wgpu test renderer |
| `snapshot` | Image snapshots via dify |
| `video` | Recording a test session as an MP4 |
| `x11` | `eframe?/x11` |

**Running an eframe::App.**
- `Harness::new_eframe(builder: impl FnOnce(&mut eframe::CreationContext) -> State) where State: eframe::App`. The app can be reached through `harness.state()` / `state_mut()` (src/lib.rs, src/builder.rs).
- Each step calls `app.logic(ui, frame)` and `app.ui(ui, frame)` inside `ctx.run_ui(..)`, then feeds `platform_output.accesskit_update` into kittest (src/app_kind.rs, src/lib.rs `step_impl`).
- No winit window or event loop is created. The context and frame are built with `CreationContext::_new_kittest` / `Frame::_new_kittest`.
- `spawn_eframe_app` opens a real window, but it is marked `#[deprecated = "Only for debugging, don't commit this."]`.

**Querying and acting.**
- kittest's `Queryable` provides `get_by_label`, `get_by_label_contains`, `get_by_role`, `get_by_role_and_label` and `get_by_value`, plus `query_*` and `*_all` variants (kittest src/query.rs).
- Nodes offer `click`, `click_accesskit`, `focus`, `type_text`, `value`, `set_text_value_accesskit`, scroll helpers and more (egui_kittest src/node.rs).
- The harness offers `key_press`, `key_combination`, `event`, `step`, `run`, `run_steps`, `input_mut` and `output` (src/lib.rs).

**Accessibility check.** After the UI settles and before each snapshot, the harness panics if an input widget has no accessible name. `with_accessibility_check(false)` turns this off ([docs.rs egui_kittest](https://docs.rs/egui_kittest/latest/egui_kittest/)).

**Window title.**
- egui builds the AccessKit root as `accesskit::Node::new(accesskit::Role::Window)` and sets no label on it (egui src/context.rs). The title therefore cannot be queried by label.
- `ViewportBuilder::title` is documented as "The title of the viewport. `eframe` will use this as the title of the native window." Changing it at runtime emits `ViewportCommand::Title(String)` (egui src/viewport.rs).
- The harness exposes the last frame's `egui::FullOutput` through `output()`. Its `viewport_output` map holds each viewport's `commands`.
- `handle_viewport_commands` acts only on `InnerSize` and, with a renderer, `Screenshot` (src/lib.rs). It does nothing with `Title` or `Close`.
- The egui_kittest docs do not describe asserting on the title or on close.

**Multiple viewports.**
- `embed_viewports` defaults to `true` in egui. In that mode a new deferred or immediate viewport "will be called immediately, embedding the new viewport in the current one, inside of a `crate::Window`", with `ViewportClass::EmbeddedWindow` (egui src/context.rs, src/viewport.rs).
- The harness does not turn that off (no `set_embed_viewports` call in egui_kittest src).

**Rendering and CI.**
- Rendering is needed only for snapshots. `default_wgpu_setup` needs no display handle ("No display handle needed for headless testing"). It prefers backends in the order Metal, Vulkan, Dx12, Gl, and prefers `DeviceType::Cpu` adapters: "CPU is the best for our purposes!" (src/wgpu.rs).
- The docs warn that GPU, driver and OS differences can make snapshot tests fail in CI. `kittest.toml` takes per-OS `threshold` / `max_failed_pixels` ([docs.rs egui_kittest](https://docs.rs/egui_kittest/latest/egui_kittest/)).
- egui's own CI runs `cargo test --all-features` on `macos-latest` "because it will run with an actual GPU". Its Linux and Windows jobs run no tests ([egui rust.yml](https://github.com/emilk/egui/blob/main/.github/workflows/rust.yml)).

### 2. rfd dialogs: what the crate offers for tests

**API** (rfd src/file_dialog.rs, src/message_dialog.rs):
- `FileDialog::new().set_title(..).set_directory(..).set_parent(..).pick_folder() -> Option<PathBuf>`.
- `AsyncFileDialog::pick_folder()` returns a future of `Option<FileHandle>`.
- `MessageDialog::new().set_level(..).set_title(..).set_description(..).set_buttons(..).show() -> MessageDialogResult`.
- rfd has no mock, test or backend-injection API. Its public API is these concrete structs. The backend is picked at compile time by `cfg` and features (src/backend.rs).

**Linux backends** (rfd crate docs in src/lib.rs):
- With the default `xdg-portal` feature, rfd uses "the XDG Desktop Portal D-Bus API through ashpd & zbus". At runtime this needs a GTK, GNOME or KDE portal backend. "The wlroots portal backend … does not implement the D-Bus API that RFD requires."
- With `default-features = false` plus `gtk3`, the GTK3 backend is used.

**Zenity fallback** (src/backend/xdg_desktop_portal.rs, src/backend/linux/zenity.rs):
- If the portal request for `pick_folder` returns an error, rfd logs it and calls `zenity::pick_folder`. That runs `Command::new("zenity")` with `--no-markup --file-selection --directory` and treats the trimmed stdout as the path.
- The changelog records "Use zenity as a fallback for XDG Portal".

**Message dialogs under xdg-portal: docs and source conflict.**

| Source | What it says |
| --- | --- |
| rfd crate docs (src/lib.rs) | "The XDG Desktop Portal has no API for message dialogs, so the `MessageDialog` and `AsyncMessageDialog` structs will not build with this backend." |
| rfd 0.15.4 source (src/backend/xdg_desktop_portal.rs) | Implements `MessageDialogImpl` for this backend by calling `zenity::message` (Ok buttons) or `zenity::question` (other buttons). On a zenity error it returns `MessageDialogResult::Cancel`. |
| rfd CHANGELOG | Lists "Zenity message dialogs for xdg portal backend". |

**Windows backend** (src/backend/win_cid): the file dialog uses COM `IFileOpenDialog`, and message dialogs use `MessageBoxW` or `TaskDialogIndirect`.

**Not documented by rfd:** how these dialogs behave without a desktop session or portal, and how to drive them from tests.

### 3. Linux OS-level automation: Xvfb, xdotool, AT-SPI

**Xvfb.** "Xvfb is an X server that can run on machines with no display hardware and no physical input devices. It emulates a dumb framebuffer using virtual memory." `-screen screennum WxHxD` sets the screen size. By default only screen 0 exists, at 1280x1024x8 ([Xvfb(1)](https://xorg.freedesktop.org/archive/current/doc/man/man1/Xvfb.1.xhtml)).

**xdotool** ([xdotool(1)](https://manpages.ubuntu.com/manpages/noble/man1/xdotool.1.html)):
- `search --name` matches "the same string that is displayed in the window titlebar".
- `--sync` blocks "until there are results. This is useful when you are launching an application".
- `getwindowname` outputs a window's title.
- `key` and `type` send keystrokes.
- It works "using X11's XTEST extension and other Xlib functions". The man page does not mention Wayland.
- eframe exposes an `x11` feature (passed through by egui_kittest as `x11`). The sources examined do not say whether an eframe app picks X11 under Xvfb.

**AT-SPI.**
- eframe's default features include `accesskit` (`egui-winit/accesskit`) (eframe Cargo.toml).
- accesskit_winit "exposes an AccessKit accessibility tree through the platform-native accessibility API on any platform supported by AccessKit".
- accesskit_unix "exposes an AccessKit accessibility tree through the AT-SPI protocol".
- AT-SPI is "a set of DBus interfaces that an application must implement". Clients such as Orca use libatspi, "a hand-written binding to the DBus interfaces for accessibility", or pyatspi2 on top of it. Odilia calls the D-Bus APIs directly with zbus ([at-spi2-core architecture](https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/architecture.html)).
- The page does not say what a headless CI needs (session bus, accessibility bus).

### 4. Windows OS-level automation: UI Automation and WinAppDriver

**UI Automation.** "Microsoft UI Automation is an accessibility framework that enables Windows applications to provide and consume programmatic information about user interfaces … UI Automation also allows automated test scripts to interact with the UI", and it "is specifically designed to provide robust functionality for automated testing scenarios". The API is COM-based and aimed at C/C++ developers ([Microsoft Learn: UI Automation](https://learn.microsoft.com/en-us/windows/win32/winauto/entry-uiauto-win32)). On Windows, accesskit_winit uses the platform-native API (see section 3). rfd's dialogs are OS dialogs (`IFileOpenDialog`, `MessageBoxW`).

**WinAppDriver** ([WinAppDriver README](https://github.com/microsoft/WinAppDriver)):
- "a service to support Selenium-like UI Test Automation on Windows Applications".
- Supports UWP, WinForms, WPF and "Classic Windows (Win32)" apps "on Windows 10 PCs".
- Requires Developer Mode.
- The README shows no release version or date and makes no statement on maintenance.
- It links a doc titled "Running WinAppDriver in CI (with Azure Pipelines)", which was not opened. The README does not state the session requirements.

## Limitations

- **rfd test hooks.** No first-hand source documents testing, faking or driving rfd dialogs. Findings in section 2 come from reading the source, not from documentation.
- **rfd docs vs. source.** They conflict on message dialogs under `xdg-portal`. Both sides are reported in section 2.
- **Title and close in egui_kittest.** No official doc covers asserting on the window title or on `ViewportCommand::Close` in a harness. Section 1 is based on source reading.
- **Headless CI recipes.** No owner documents a recipe for:
  - egui_kittest wgpu snapshots on Linux or Windows CI (software Vulkan, WARP, etc.); egui's own CI only tests on macOS;
  - AT-SPI on a headless Linux runner;
  - WinAppDriver on a non-interactive Windows runner (the "Running WinAppDriver in CI" doc was not opened).
- **Not examined:**
  - whether an eframe app runs under Xvfb with the wgpu renderer without a GPU;
  - Wayland-native automation tools;
  - concrete AT-SPI client libraries for Rust (beyond the mention of Odilia/zbus);
  - Microsoft's newer Windows automation projects;
  - `cargo test` main-thread constraints on Linux and Windows. The harness docs mention them only for macOS.
- **Not fetched:** the egui_kittest examples and tests directories, and the AccessKit website.

## Recommended reading

- [egui_kittest on docs.rs](https://docs.rs/egui_kittest/latest/egui_kittest/): the official harness, query and snapshot workflow, and the CI caveats.
- [kittest README](https://github.com/rerun-io/kittest): the Testing-Library-style idea behind querying egui through AccessKit.
- [rfd crate docs, "Linux & BSD backends"](https://docs.rs/rfd/latest/rfd/#linux--bsd-backends): which dialog backend runs where, and its runtime needs.

## References

1. egui_kittest 0.37.0 source and README (crates.io package; repo https://github.com/emilk/egui/tree/main/crates/egui_kittest): `src/lib.rs`, `src/builder.rs`, `src/app_kind.rs`, `src/node.rs`, `src/wgpu.rs`, `Cargo.toml`.
2. egui_kittest docs, https://docs.rs/egui_kittest/latest/egui_kittest/
3. kittest 0.5.0 source and README, https://github.com/rerun-io/kittest
4. egui 0.37.0 source: `src/context.rs`, `src/viewport.rs`, https://github.com/emilk/egui
5. eframe 0.37.0 `Cargo.toml`; egui-winit 0.37.0 `src/lib.rs`.
6. egui CI workflow, https://github.com/emilk/egui/blob/main/.github/workflows/rust.yml
7. rfd 0.15.4 source, docs and CHANGELOG, https://github.com/PolyMeilex/rfd, https://docs.rs/rfd
8. accesskit_winit 0.34.2 and accesskit_unix 0.24.1 READMEs, https://github.com/AccessKit/accesskit
9. Xvfb(1), https://xorg.freedesktop.org/archive/current/doc/man/man1/Xvfb.1.xhtml
10. xdotool(1), https://manpages.ubuntu.com/manpages/noble/man1/xdotool.1.html
11. at-spi2-core architecture, https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/architecture.html
12. Microsoft Learn, UI Automation, https://learn.microsoft.com/en-us/windows/win32/winauto/entry-uiauto-win32
13. WinAppDriver README, https://github.com/microsoft/WinAppDriver
