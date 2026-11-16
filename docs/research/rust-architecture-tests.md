# Architecture tests for the dependency rule between Cargo workspace crates

Researched 2026-11-16. Versions and quotes are as published on that date.

## Abstract

Four approaches were examined. Three of them read Cargo's own dependency graph, so they can catch a third-party crate (such as a UI crate) declared in the wrong workspace crate:

1. **A Rust test that reads `cargo metadata`.** `cargo metadata --format-version 1` prints JSON that includes `resolve.nodes`: every package with its dependencies and their kind (`"dev"`, `"build"` or `null` for normal). The test asserts the allowed edges per crate. Cargo's docs point to the `cargo_metadata` crate (0.23.1) for reading this JSON from Rust. Such a test can sit in an integration-test file under some crate's `tests/` directory.
2. **`cargo tree` in a script or CI step.** `cargo tree -p <crate> --depth 1 -e normal --prefix none` lists a crate's direct normal dependencies, and `-i <crate>` shows who depends on a crate. Cargo states no rule-check mode for it, so a script would have to compare its output with the allowed list.
3. **cargo-deny `bans`.** A `deny` entry can ban a crate, and `wrappers` lists the only crates that may depend on it directly. A non-empty `allow` list denies every crate that is not on it. `--manifest-path <member>/Cargo.toml` makes that one member the graph root, and `--config` picks the config file. cargo-deny runs as a cargo subcommand, typically in CI.
4. **Dedicated architecture-test crates** (`arch_test_core`/`cargo-archtest` 0.1.5, last updated 2021; `archaven` 1.1.0). These check `use` relationships between **modules inside one crate's source**. Their docs do not describe checking Cargo dependencies between workspace crates.

First-hand sources fell short in four places (see Limitations). No owner documents a usual place for workspace-wide architecture tests. No owner states that `cargo tree`'s text output is stable. The `cargo_metadata` docs page that was fetched did not list its field names. Cargo's docs do not state the claim in the question that a build refuses only cycles.

## Question

How can architecture tests be written in Rust to enforce the dependency rule between the crates of a Cargo workspace with four crates (`domain`, `use_cases`, `adapters`, `app`)? `domain` may depend on nothing but the standard library, and `use_cases` only on `domain`. The tests must also catch a third-party library (for example a UI crate) added to the wrong crate. Where do such tests usually live: in their own crate, in a `tests/` folder, in a CI step, or as a cargo subcommand?

Why: the project rules make architecture tests mandatory and require seeing each test fail once on purpose.

## Method

- First-hand sources only: the Cargo Book (commands `cargo metadata` and `cargo tree`, the targets reference, the environment-variables reference), docs.rs for `cargo_metadata`, the cargo-deny book, and the READMEs or docs of `cargo-modules`, `arch_test` and `archaven`. Crate version metadata came from the crates.io API.
- One web search was used to find candidate architecture-test crates. The search result itself is not cited as evidence.
- The flags of `cargo metadata` and `cargo tree` were confirmed with `--help` against local cargo 1.99. Nothing was built or run against the workspace.
- Size: four approaches, about one paragraph each.

## Findings

### 1. A Rust test over `cargo metadata` (Cargo's documented machine-readable graph)

`cargo metadata` outputs "JSON to stdout containing information about the workspace members and resolved dependencies". Its `resolve` section is "The resolved dependency graph for the entire workspace". Each entry in `resolve.nodes` has an `id` and `deps`. Each dep has `name`, `pkg` and `dep_kinds`, and each `dep_kinds` entry has a `kind` ("dev", "build", or null for a normal dependency) and a `target` platform. By default the resolve "includes all dependencies for all target platforms"; `--filter-platform` narrows it. `--no-deps` sets `resolve` to null, and the `packages` array then still lists each member's declared dependencies "as an unaltered reproduction of the information within `Cargo.toml`". The format "is subject to change", and Cargo recommends passing `--format-version` (only `1` exists). Within one format version, Cargo may still add fields and enum values. For Rust code, Cargo points to "the cargo_metadata crate … for a Rust API for reading the metadata" ([Cargo: cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html)). On docs.rs, `cargo_metadata` is at 0.23.1 and offers `MetadataCommand::new().manifest_path(...).exec()` ([docs.rs: cargo_metadata](https://docs.rs/cargo_metadata/latest/cargo_metadata/)).

On where such a test can live: "Files located under the `tests` directory are integration tests … Cargo will compile each of these files as a separate crate". They "are also linked with the `[dependencies]` and `[dev-dependencies]`", so `cargo_metadata` can be a dev-dependency ([Cargo: targets](https://doc.rust-lang.org/cargo/reference/cargo-targets.html)). Cargo sets `CARGO` ("Path to the `cargo` binary performing the build") and `CARGO_MANIFEST_DIR` ("The directory containing the manifest of your package"), and this "applies for running binaries with `cargo run` and `cargo test` as well" ([Cargo: environment variables](https://doc.rust-lang.org/cargo/reference/environment-variables.html)). A test can use these to locate the workspace.

### 2. `cargo tree` as a CI or script check

The relevant flags are:
- `-p/--package` picks the root package.
- `--workspace` covers all members.
- `--depth 1` "displays the direct dependencies". `--depth workspace` "only shows the dependencies that are member of the current workspace".
- `-e/--edges` selects edge kinds: `normal`, `build`, `dev`, `no-dev`, `no-proc-macro` and others. The default is `normal,build,dev`.
- `-i/--invert` "display[s] the packages that depend on the given package".
- `--prefix none` prints "a flat list", and `-f/--format` sets the text printed per package.

([Cargo: cargo tree](https://doc.rust-lang.org/cargo/commands/cargo-tree.html); flags confirmed with local `cargo tree --help`, which also lists a `public` edge kind and `--prune`.) The page offers no assert or fail-on-match mode, and it says nothing about whether its text output is stable.

### 3. cargo-deny `bans` (dedicated tool, cargo subcommand)

- `deny` takes package specs ("Determines specific crates that are denied").
- `wrappers` "allows specific crates to have a direct dependency on the banned crate but denies all transitive dependencies on it". Example: `deny = [{ crate = "…", wrappers = ["this-can-use-it"] }]`.
- `allow`: "If the `allow` list has one or more entries, then any crate not in that list will be denied". `allow-workspace` (default false) "automatically allows all workspace members even when using a deny-by-default policy".
- Each entry can carry a `reason`.

([cargo-deny: bans config](https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html))

On scope: with `--manifest-path` pointing at a member's manifest, "only that crate will be used as a graph root", plus the workspace crates it depends on. `--workspace` forces all members to be roots, `--exclude` removes packages, and `--exclude-dev` drops dev-dependencies from the graph ([cargo-deny: common CLI](https://embarkstudios.github.io/cargo-deny/cli/common.html)). The config is found by walking up from the manifest directory, looking for `deny.toml`, `.deny.toml`, `.cargo/deny.toml` or `.config/deny.toml`. `--config <path>` selects a specific file instead ([cargo-deny: config](https://embarkstudios.github.io/cargo-deny/checks/cfg.html)). The docs do not show a per-member rule inside one config file. The per-crate options documented are `wrappers` and running with a different root or config.

### 4. Dedicated architecture-test crates (module level, not crate level)

- **`arch_test`.** "ArchTest is a rule based architecture testing tool" that "applies static analyses on the specified rust project to extract use relationships". Rules include `MayNotAccess`, `MayOnlyBeAccessedBy`, `NoModuleCyclicDependencies` and `NoParentAccess`. They are defined either in `architecture.json` or in a Rust test against a `ModuleTree` built from `src/lib.rs`. It runs as `cargo archtest` or as the dev-dependency `arch_test_core` ([GitHub: Geigerkind/arch_test README](https://github.com/Geigerkind/arch_test)). The latest version on crates.io is 0.1.5, updated 2021-06-15 ([crates.io API: arch_test_core](https://crates.io/api/v1/crates/arch_test_core)).
- **`archaven` 1.1.0.** "Put your Rust module dependency rules in tests". It "scans Rust source files, finds dependencies between module paths, checks them against your rules". Imports from external crates are recorded only with `include_external_dependencies()` ([docs.rs: archaven 1.1.0](https://docs.rs/crate/archaven/1.1.0)).
- **`cargo-modules`.** Its `dependencies --acyclic` "returns an error" on cycles and `orphans --deny` "Returns a failure code". It describes analysing "a crate's internal structure" ([GitHub: cargo-modules README](https://github.com/regexident/cargo-modules)).

None of these three documents a check of `Cargo.toml` dependencies between workspace crates.

## Limitations

- **Where tests usually live:** no first-hand source documents a convention for workspace-wide architecture tests: their own crate, one member's `tests/`, a CI step, or a subcommand. The Cargo targets page covers a single package and does not mention workspaces. Only the options are reported above.
- **`cargo_metadata` API details:** the docs.rs landing page that was fetched did not list the field names (`workspace_members`, `resolve`, `DependencyKind` variants). They were not checked against the crate's source.
- **`cargo tree` output stability:** not stated by Cargo.
- **"A plain build catches only cycles":** taken from the brief. No Cargo reference page stating it was opened.
- **Not examined:** other crates from the search (`mille`, `layered-crate`, `rvtest`, `arch_validation_core`), `cargo-depgraph`, `cargo-guppy`/`guppy`, and how cargo-deny treats a `[workspace.dependencies]` entry that a member does not use. No approach was tried out in this workspace, and none was made to fail on purpose.

## Recommended reading

- [Cargo Book: cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html): the JSON shape of the dependency graph that any custom architecture test would read.
- [cargo-deny Book: bans configuration](https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html): how deny, allow and wrappers express "only these crates may use X".
- [Cargo Book: cargo tree](https://doc.rust-lang.org/cargo/commands/cargo-tree.html): quick manual inspection of who depends on what, with examples.

## References

- Cargo Book, `cargo metadata`: https://doc.rust-lang.org/cargo/commands/cargo-metadata.html
- Cargo Book, `cargo tree`: https://doc.rust-lang.org/cargo/commands/cargo-tree.html
- Cargo Book, Cargo Targets (integration tests): https://doc.rust-lang.org/cargo/reference/cargo-targets.html
- Cargo Book, Environment Variables: https://doc.rust-lang.org/cargo/reference/environment-variables.html
- Local `cargo metadata --help` and `cargo tree --help`, cargo 1.99
- docs.rs, `cargo_metadata` 0.23.1: https://docs.rs/cargo_metadata/latest/cargo_metadata/
- cargo-deny Book, bans config: https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html
- cargo-deny Book, common CLI options: https://embarkstudios.github.io/cargo-deny/cli/common.html
- cargo-deny Book, config file: https://embarkstudios.github.io/cargo-deny/checks/cfg.html
- `arch_test` README: https://github.com/Geigerkind/arch_test
- crates.io API, `arch_test_core`: https://crates.io/api/v1/crates/arch_test_core
- `archaven` 1.1.0 on docs.rs: https://docs.rs/crate/archaven/1.1.0
- `cargo-modules` README: https://github.com/regexident/cargo-modules
