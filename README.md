# Code Navigator

A live, zoomable graph of your repository that shows where it changed and what changed, whether an agent or you made the change.

![Following the changes: the graph zooms onto the two changed files, the diff beside it](docs/images/follow-changes.png)

When AI agents write the code, you lose the picture of the repository: its structure fades from view, and changes in places you would not expect go unnoticed. Code Navigator keeps both in one window, next to your editor and your agent.

## What it does

- **Shows the repository as a graph** of its parts and how they depend on each other. Zoom in and a node opens to show its folders, files, classes and methods.
- **Follows the changes.** Changed nodes are ringed in orange. With *Follow changes* on, the graph shows only them and glides so that all of them fit, whenever the changes change. In between you zoom freely.
- **Shows the diff live** beside the graph, for all changes or for the nodes you pick.
- **Compares with any commit**: the last commit, the last push, or a recent commit.

![The whole demo repository: ten areas, two of them changed](docs/images/whole-graph.png)

Select a node, or hover over one, and its dependencies light up with their counts:

![Inside one area, the dependencies of the selected part lit up](docs/images/zoomed-in.png)

The reference commit is one dropdown: the last commit, the last push, the recent commits, and a field to filter them or to type a commit hash.

![The reference commit dropdown, open](docs/images/reference-commit.png)

The screenshots show a made-up demo repository of 10,000 classes.

## Languages

- **Rust**: Cargo workspaces and crates, down to types and their methods.
- **TypeScript and JavaScript**: packages and workspaces, down to classes, functions and methods.
- **.NET**: solutions and MSBuild projects; C# and C++ code, managed or native.

## Getting started

Code Navigator runs on Linux and Windows. Download a build from the latest run of the [build workflow](https://github.com/sbradl/code-navigator/actions/workflows/build.yml), or build it yourself with Rust:

```sh
cargo run --release -p app            # asks for the repository folder
cargo run --release -p app -- ~/shop  # opens ~/shop
```

On Linux, building needs the packages that eframe uses: `libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev` on Debian and Ubuntu.

The repository has to be a git repository. Right-click a node to zoom to it, show only it and the changes, open it in your editor, or show its diff. Right-click the background to export the graph as JSON. The cog at the top right picks your editor.

## Development

Tasks run with [mise](https://mise.jdx.dev):

| Task | What it does |
|---|---|
| `mise run check` | Format, architecture rules and tests; CI and the pre-push hook run the same |
| `mise run install-hooks` | Once after cloning: the pre-push hook runs the checks |
| `mise run zoom-performance` | Times zooming through large made-up repositories |
| `mise run readme-screenshots` | Renders these screenshots from the demo repository |
| `mise run build-windows` | Builds `code-navigator.exe` from Linux |

The code follows the rules in [AGENTS.md](AGENTS.md) and [DDD-CleanArchitecture-Guidelines.md](DDD-CleanArchitecture-Guidelines.md). Why the project exists, and what it won't be: [docs/vision.md](docs/vision.md).
