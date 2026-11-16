# Rust technology for the main window and the native folder dialog

Researched 2026-11-15. All versions and quotes are as published on that date.

## Abstract

Five window/UI technologies and two folder-dialog crates were examined against first-hand sources only. The note reports facts; it does not pick a winner.

**Folder dialog.** `rfd` (0.18.0) and `native-dialog` (0.9.7) both offer a blocking "pick one folder" call on Linux and Windows. They differ on Linux: `rfd` talks to the XDG Desktop Portal by default (GTK3/GTK4 as opt-in alternatives, `zenity` as fallback), while `native-dialog` requires one of the external programs Zenity, KDialog or YAD to be installed and returns an error otherwise. egui's own README points to `rfd` for file dialogs. GPUI ships its own path prompt.

**Window / UI.** All five candidates state Linux and Windows support and all render on the GPU:

| Candidate | GPU path for custom graph drawing | Menu | Window title | Stated maturity / licence |
|---|---|---|---|---|
| winit + wgpu (no UI toolkit) | wgpu directly: Vulkan and DX12 "first class" on Windows, Vulkan on Linux | none; winit "does not directly expose ... creating native menus". `muda` adds native menus on Windows; on Linux it needs a GTK window | `with_title` / `set_title` | winit 0.30.13 stable, 0.31 in beta |
| egui + eframe | wgpu by default; custom wgpu via `egui_wgpu::Callback`; built-in pan/zoom container `Scene` | drawn by egui (`MenuBar`), not native | `ViewportBuilder`, `ViewportCommand::Title` | 0.37.0; "If you want something that doesn't break when you upgrade it, egui isn't for you (yet)"; MIT OR Apache-2.0 |
| iced | wgpu renderer; `canvas` widget (2D) and `shader` widget (custom wgpu) | no menu-bar widget listed in the built-in widgets | `.title(...)`, may depend on state | 0.14.0; "Iced is currently experimental software" |
| Slint | FemtoVG / Skia renderers; wgpu interop behind `unstable-wgpu-*` features | `MenuBar` element; native via `muda` on Windows and macOS; Linux not stated | `Window.title` property | 1.18.1; GPLv3, royalty-free, or commercial licence |
| GPUI | own GPU renderer; `canvas` element and `Path`/`PathBuilder` | `App::set_menus` | window/titlebar options | 0.2.2; "still pre-1.0. There will often be breaking changes"; Apache-2.0 |

First-hand sources fell short in four places (see Limitations): no owner publishes graph-rendering performance figures; Slint does not state how its menu bar is rendered on Linux; `muda` does not state whether it works with winit windows on Linux; GPUI's Windows support is stated in the repository README but the published 0.2.2 crate docs say "macOS or Linux".

## Question

Which Rust technology should show (a) the native folder-selection dialog and (b) the main window of a desktop app whose main content is a fast, GPU-accelerated graph (nodes, dependencies drawn as lines, zoom in and out), with only a few other UI components such as a menu and a window title?

Context: the app is written in Rust. The folder dialog appears immediately when the app opens; then the main window opens with the chosen folder's path in its title. Linux and Windows are mandatory.

## Method

- First-hand sources only: each project's own README, its own docs on docs.rs or its own docs site, its own source/manifest files, its own blog, and the freedesktop portal specification.
- Size limit from the brief: up to five window/UI technologies, up to two folder-dialog technologies.
- Examined window/UI technologies: winit + wgpu (with `muda` as the menu add-on its ecosystem offers), egui + eframe, iced, Slint, GPUI.
- Examined folder-dialog technologies: `rfd`, `native-dialog`.
- Nothing was built or run. No benchmark was made. Every statement below is what the owner's source says.
- The recommended-reading list is an introduction, not evidence, and contains one community-maintained page.

## Findings

### Folder dialog

#### rfd (Rusty File Dialogs) 0.18.0

- "Rusty File Dialogs is a cross platform Rust library for using native file open/save dialogs." It "provides both asynchronous and synchronous APIs." [R1]
- Supported platforms: Windows, macOS, "Linux & BSDs (GTK or XDG Desktop Portal)", WASM32 (async only). [R1][R2]
- Folder picking: `FileDialog::pick_folder(self) -> Option<PathBuf>`, "Pick one folder". The feature table lists PickFolder as supported on Linux, Windows and macOS. [R2][R3]
- Linux backends [R2]:
  - "The XDG Desktop Portal backend is used with the `xdg-portal` Cargo feature which is enabled by default." It shows the GTK or KDE file dialog depending on the desktop at runtime.
  - A portal backend (GTK, GNOME or KDE) must be installed at runtime; the wlroots portal backend does not implement the D-Bus API rfd needs.
  - The GTK backend is used when default features are disabled and `gtk3` or `gtk4` is enabled; it needs the C library and development headers.
  - `zenity` is used for file dialogs if the portal fails, and for message dialogs.
- Parent window: `set_parent` accepts any `HasWindowHandle + HasDisplayHandle`; "Set parent windows explicitly (optional)". Supported on Windows, Mac, Linux (XDG only). [R3]
- Dialog title (`set_title`) and starting directory (`set_directory`) are supported on Linux, Windows and Mac. [R3]
- Thread/event-loop notes exist only for macOS (async dialogs need an `NSApplication`; "It is also recommended to spawn dialogs on your main thread"). The docs give no such restriction for Windows or Linux. [R2]
- Licence: MIT. [R2]
- The portal itself: the freedesktop FileChooser portal's `OpenFile` method has a `directory` option, "Whether to select for folders instead of files. Default is to select files." "This option was added in version 3." [R4]

#### native-dialog 0.9.7

- "Supports GNU/Linux, BSD, macOS and Windows." [R5]
- Folder picking: `FileDialogBuilder::open_single_dir`, "Builds a dialog that let users to open one directory." [R6]
- Linux: "The implementation for Linux and BSD requires either Zenity, KDialog, or YAD being installed." If none is installed the call returns a `MissingDep` error. The README does not mention portals. [R5]
- Windows: dialogs can look "Ugly or blurry"; the README says to "Turn on crate features or embed manifests into the `.exe`" for visual styles and DPI awareness. [R5]
- Owner window: `set_owner<W: HasWindowHandle>`, "Sets the owner of the dialog." [R6]
- Both a blocking form (`.show()`) and an async form (`.spawn().await`) are shown. [R5]

#### Built-in alternatives seen while examining the window technologies

- egui's README, on file dialogs: "The async version of rfd supports both native and Wasm." [R9]
- GPUI: `App::prompt_for_paths(options: PathPromptOptions)`, "Displays a platform modal for selecting paths." "May return an error on Linux if the file picker couldn't be opened." [R20]

### Window / UI technologies

#### 1. winit + wgpu (no UI toolkit)

- winit: "Winit is a window creation and management library." It is "designed to be a low-level brick in a hierarchy of libraries." To show something in the window "you need to use the platform-specific getters provided by winit, or another library." [R7]
- winit desktop platforms: Windows, macOS, Unix via X11 and via Wayland, Redox OS. [R8]
- Menus: winit "does not directly expose functionality for drawing inside windows or creating native menus." [R8]
- Title: `WindowAttributes::with_title`, "Sets the initial title of the window in the title bar. The default is `"winit window"`." It refers to `Window::set_title`. [R10]
- Versions: docs.rs latest is 0.30.13; the repository README's dependency snippet shows `0.31.0-beta.4`; MSRV 1.88. [R7][R10]
- wgpu: "`wgpu` is a cross-platform, safe, pure-Rust graphics API." "It runs natively on Vulkan, Metal, D3D12, and OpenGL; and on top of WebGL2 and WebGPU on wasm." [R11]
- wgpu support table [R11]: Windows has first-class Vulkan and DX12, and best-effort OpenGL 3.3+ (or via ANGLE); Linux/Android has first-class Vulkan and best-effort GL ES 3.0+. MSRV 1.87.
- Menu add-on `muda` 0.21.2 ("Menu Utilities library for Desktop Applications") [R12][R13]:
  - Platforms: Windows, macOS, "Linux/BSD with GTK 3 or GTK 4".
  - Windows: `menu.init_for_hwnd(window_hwnd)` (unsafe).
  - Linux: `menu.init_for_gtk_window(&gtk_window, Some(&vertical_gtk_box))`; the call takes a GTK window.
  - With winit or tao: "You should use `MenuEvent::set_event_handler` and forward the menu events to the event loop".
  - muda's own winit example attaches the menu bar under `cfg(target_os = "windows")` and `cfg(target_os = "macos")`; it has no Linux block. [R14]

#### 2. egui + eframe 0.37.0

- "egui ... is a simple, fast, and highly portable immediate mode GUI library for Rust." [R9]
- "`eframe` is the official framework library for writing apps using `egui`." "The app can be compiled both to run natively (for Linux, Mac, Windows, and Android) or as a web app." On native it uses `egui-winit`. [R15]
- Rendering: "`eframe` defaults to using wgpu for rendering." glow (OpenGL) is opt-in. [R15]
- Custom GPU drawing: "There are multiple ways to combine egui with 3D." "`Shape::Callback` will call your code when egui gets painted". "You can also render your 3D scene to a texture and display it using `ui.image(…)`." [R9] `egui_wgpu::Callback`: "You can use this to do custom wgpu rendering in an egui app." [R16]
- Pan and zoom: `egui::Scene`, "A container that allows you to zoom and pan." Default zoom range is `0.0..=1.0` (no zooming in past 1:1 unless changed). "Note that text rendering becomes blurry when you zoom in: https://github.com/emilk/egui/issues/4813." [R17]
- Repaint: "`egui` only repaints when there is interaction (e.g. mouse movement) or an animation". [R9]
- Menu: `MenuBar`, "Horizontal menu bar where you can add `MenuButton`s. The menu bar goes well in a `crate::Panel::top`". It is an egui widget placed in egui panels; [R18] the README lists "Native looking interface" as a non-goal and says "If you want a GUI that looks native, egui is not for you." [R9]
- Title: `NativeOptions::viewport`, "This is where you set things like window title and size." [R19] At runtime: `ViewportCommand::Title`, "Set the window title." [R21]
- Stability: "If you want something that doesn't break when you upgrade it, egui isn't for you (yet)." [R9]
- Linux build packages listed by eframe: `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev`. [R15]
- Licence: "egui is licensed under MIT OR Apache-2.0." [R9]

#### 3. iced 0.14.0

- "A cross-platform GUI library for Rust focused on simplicity and type-safety." [R22]
- "Cross-platform support (Windows, macOS, Linux, and the Web)". [R22]
- Renderers: "Two built-in renderers leveraging `wgpu` and `tiny-skia`": `iced_wgpu` "supporting Vulkan, Metal and DX12", and `iced_tiny_skia` "offering a software alternative as a fallback." [R22]
- Custom drawing: `canvas` widget, "Canvases can be leveraged to draw interactive 2D graphics" (feature `canvas`); `shader` widget, "A custom shader widget for wgpu applications" / "A widget which can render custom shaders with Iced's `wgpu` backend." (feature `wgpu`). [R23][R24]
- Menu: the built-in widget list contains no menu or menu-bar widget. [R23]
- Title: `Application::title(self, title: impl TitleFn<State>)`, "Sets the title of the Application."; the title function receives the state. [R25]
- Stability: "Iced is currently experimental software." [R22]

#### 4. Slint 1.18.1

- "Slint is an open-source declarative GUI toolkit to build native user interfaces for any device." Desktop: Windows, macOS, Linux. [R26]
- Backends: `winit` (built in by default), `qt` (on Linux if Qt is installed), `linuxkms`. [R27]
- Renderers [R27]:
  - FemtoVG: OpenGL; with `renderer-femtovg-wgpu`, Metal, Vulkan and Direct3D.
  - Skia: OpenGL, Metal, Vulkan, Direct3D; large disk footprint.
  - Vello: GPU compute via wgpu; experimental, never selected automatically.
  - Software and Qt (QPainter): no GPU acceleration.
- wgpu interop: Slint 1.12 announced "Embed WGPU based rendering libraries such as Bevy into your Slint App"; the integration "opens the door to 3D graphics and integrating of other graphical crates in the Rust ecosystem". [R28] The crate exposes it as `unstable-wgpu-29` / `unstable-wgpu-30` features ("WGPU 29.x specific types and re-exports."). The crate also has `set_rendering_notifier` with `RenderingState` and `GraphicsAPI` ("low-level access to specific graphics APIs used by the renderer"). [R29]
- Menu: "Use the `MenuBar` element in a Window to declare the structure of a menu bar". "Depending on the platform, the menu bar might be native or rendered by Slint." [R30] "On Windows and macOS, we're using the muda crate behind the scenes to render menus for a native look and feel." [R31]
- Title: `Window.title`, "The window title that is shown in the title bar." Default: the name of the running program. [R30]
- Licence, "at your choice": the Royalty-free License for proprietary desktop, mobile or web applications; GNU GPLv3 for open-source applications; a Commercial licence. [R26]

#### 5. GPUI 0.2.2

- "GPUI is a hybrid immediate and retained mode, GPU accelerated, UI framework for Rust". [R32]
- Platforms, per the repository README: macOS ("Rendering uses Metal"); Linux / FreeBSD (enable "at least one windowing backend for desktop windows: `wayland`, `x11`, or both"); Windows ("Windowing uses Win32 and text uses DirectWrite."). [R32]
- Conflict, side by side: the docs.rs page of the published crate 0.2.2 says "You'll also need to use the latest version of stable Rust and be on macOS or Linux." [R33] The repository README (main branch) lists Windows as above. [R32] The manifest on main has a `windows-manifest` default feature. [R34]
- Custom drawing: `canvas`, "Construct a canvas element with the given paint callback. Useful for adding short term custom drawing to a view."; `Path`, "A line made up of a series of vertices and control points."; `PathBuilder`. "Elements have total control over how they and their child elements are rendered." [R32][R33]
- Menu: `App::set_menus(&self, menus: Vec<Menu>)`, "Sets the menu bar for this application. This will replace any existing menu bar." No platform note. [R20]
- Title: `WindowOptions` and `TitlebarOptions` ("The options that can be configured for a window's titlebar"). [R33]
- Stability: "GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions." [R32] "For the near future, GPUI is tied to Zed, so contributions will need to be made there." [R35]
- Licence: Apache-2.0. [R34]

## Limitations

Where first-hand sources fell short:

- **Performance.** No owner publishes figures for drawing large node-and-line graphs. "Fast" could not be compared from first-hand sources; it would need a measurement.
- **Slint menu bar on Linux.** Slint states native menus on Windows and macOS only; how the menu is drawn on Linux is not stated in the pages read.
- **muda with winit on Linux.** muda's Linux call needs a GTK window and its winit example has no Linux block. No muda or winit page read states outright whether a winit window can carry a muda menu bar on Linux.
- **GPUI on Windows.** README (main) and published crate docs (0.2.2) disagree; which published version first supports Windows was not established. Whether `set_menus` shows a menu bar on Linux and Windows was not stated.
- **iced menus.** Only the built-in widget list was checked. Third-party menu crates were not examined.
- **Dialog before the first window.** No source states a restriction on calling a blocking folder dialog before any window exists on Linux or Windows; no source confirms it explicitly either. The only documented restriction is rfd's macOS note.

Not examined (outside the brief's size):

- Other window/UI technologies: Tauri (webview), Bevy, Dioxus, Xilem/Vello, Makepad, Freya, GTK4 and Qt bindings, FLTK, SDL.
- Other dialog routes: `ashpd` (portal directly), `tinyfiledialogs`, Tauri's dialog plugin, calling the Windows shell dialog API directly.
- Graph layout libraries, text rendering in a bare winit + wgpu app, accessibility, packaging, binary size, build times, Wayland-specific behaviour, HiDPI behaviour.
- macOS (not required by the brief).

## Recommended reading

1. [egui README](https://github.com/emilk/egui/blob/main/README.md) - the owner's own short overview of what an immediate-mode GUI is, who it is for and who it is not for; a good yardstick for reading the other toolkits' claims.
2. [Learn Wgpu: "The Window" tutorial](https://sotrh.github.io/learn-wgpu/beginner/tutorial1-window/) - shows concretely what "winit + wgpu with no toolkit" means in code (community tutorial, not the owners').
3. [Are we GUI yet?](https://areweguiyet.com/) - community-maintained map of the Rust GUI landscape; headline: "The roots aren't deep but the seeds are planted." (second-hand overview).

## References

All accessed 2026-11-15.

- [R1] rfd README - https://github.com/PolyMeilex/rfd/blob/master/README.md
- [R2] rfd 0.18.0 crate docs - https://docs.rs/rfd/latest/rfd/
- [R3] rfd `FileDialog` - https://docs.rs/rfd/latest/rfd/struct.FileDialog.html
- [R4] XDG Desktop Portal, FileChooser spec - https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.FileChooser.html
- [R5] native-dialog README - https://github.com/native-dialog-rs/native-dialog-rs/blob/master/README.md
- [R6] native-dialog 0.9.7 `FileDialogBuilder` - https://docs.rs/native-dialog/latest/native_dialog/struct.FileDialogBuilder.html
- [R7] winit README - https://github.com/rust-windowing/winit/blob/master/README.md
- [R8] winit FEATURES.md - https://github.com/rust-windowing/winit/blob/master/FEATURES.md
- [R9] egui README - https://github.com/emilk/egui/blob/main/README.md
- [R10] winit 0.30.13 `WindowAttributes` - https://docs.rs/winit/latest/winit/window/struct.WindowAttributes.html
- [R11] wgpu README - https://github.com/gfx-rs/wgpu/blob/trunk/README.md
- [R12] muda README - https://github.com/tauri-apps/muda/blob/dev/README.md
- [R13] muda 0.21.2 crate docs - https://docs.rs/muda/latest/muda/
- [R14] muda winit example - https://github.com/tauri-apps/muda/blob/dev/examples/winit.rs
- [R15] eframe README - https://github.com/emilk/egui/blob/main/crates/eframe/README.md
- [R16] egui-wgpu 0.37.0 `Callback` - https://docs.rs/egui-wgpu/latest/egui_wgpu/struct.Callback.html
- [R17] egui 0.37.0 `Scene` - https://docs.rs/egui/latest/egui/containers/struct.Scene.html
- [R18] egui `MenuBar` - https://docs.rs/egui/latest/egui/containers/menu/struct.MenuBar.html
- [R19] eframe 0.37.0 `NativeOptions` - https://docs.rs/eframe/latest/eframe/struct.NativeOptions.html
- [R20] gpui 0.2.2 `App` - https://docs.rs/gpui/latest/gpui/struct.App.html
- [R21] egui `ViewportCommand` - https://docs.rs/egui/latest/egui/viewport/enum.ViewportCommand.html
- [R22] iced README - https://github.com/iced-rs/iced/blob/master/README.md
- [R23] iced 0.14.0 widget list - https://docs.rs/iced/latest/iced/widget/index.html
- [R24] iced `shader` module - https://docs.rs/iced/latest/iced/widget/shader/index.html
- [R25] iced `Application` - https://docs.rs/iced/latest/iced/application/struct.Application.html
- [R26] Slint README - https://github.com/slint-ui/slint/blob/master/README.md
- [R27] Slint docs, backends and renderers - https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/
- [R28] Slint 1.12 release blog - https://slint.dev/blog/slint-1.12-released
- [R29] slint 1.18.1 crate docs - https://docs.rs/slint/latest/slint/
- [R30] Slint docs, Window reference - https://docs.slint.dev/latest/docs/slint/reference/window/window/
- [R31] Slint 1.10 release blog - https://slint.dev/blog/slint-1.10-released
- [R32] GPUI README - https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md
- [R33] gpui 0.2.2 crate docs - https://docs.rs/gpui/latest/gpui/
- [R34] GPUI Cargo.toml - https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml
- [R35] GPUI site - https://www.gpui.rs/
