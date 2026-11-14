# Codebase dependency-graph visualizers and agent-change review tools: what five products state about themselves

Research date: 2026-11-14. All sources accessed 2026-11-14.

## Abstract

Five products were examined from their makers' own material: three dependency-graph tools (SciTools Understand 8.0, Sourcetrail 2021.4.19, code-review-graph 2.4.0) and two agent-change review tools (Zed 1.28.1, Conductor 0.94.2).

No examined product documents all of: a zoomable multi-language dependency graph, dependency-direction filtering, live highlighting of agent changes in the graph, and a diff of all uncommitted or unpushed work.

- **Graph tools.** Understand documents 14 language families, "Depends On" / "Depended On By" graphs at file, class and architecture level, and "Compare" graph variants that colour added/removed/modified entities against a comparison database built from a Git commit, with a side-by-side diff. Sourcetrail (archived December 2021) covers C/C++, Java and Python, shows incoming and outgoing dependencies of the selected symbol, and documents no Git or diff feature. code-review-graph lists roughly 20 languages, offers caller/callee/importer queries and "blast radius" from a Git diff, a force-directed HTML graph with a neighbourhood view "seeded from a ... change", incremental updates via hooks and watch mode, and no diff view.
- **Agent-change tools.** Zed documents a multibuffer review of agent edits with per-hunk accept/reject, plus a Project Diff of Git changes in split or unified mode with word-level highlighting; it documents no dependency graph. Conductor documents a per-workspace Diff Viewer with unified mode, commit filtering and line comments sent back to the agent; it documents no dependency graph and does not state what the diff is compared against.
- **Gaps in first-hand material.** Speed on large repositories is stated with numbers only by code-review-graph (about 40 s cold build, about 2.5 s re-index on ~3,000 files) and as sizing guidance by Understand (about 1 GB RAM per million lines; command-line parsing advised from about 8 million lines). Level of detail tied to zoom is stated by none. Display of unpushed commits is stated by none.

## Question

Which standalone tools show a codebase as a zoomable dependency graph across many programming languages, and which tools show an AI coding agent's pending (uncommitted / unpushed) changes in context? For each product: language coverage, speed on large repositories, filtering by "what depends on this" / "what does this depend on", highlighting of changed parts in the graph, and quality of the diff view.

Asked to inform a product vision for an application that visualizes a codebase as a zoomable graph of source constructs and dependencies, works for many languages, narrows the view by dependency direction, ties level of detail to zoom level, highlights live where coding agents changed code, and gives a readable diff of all uncommitted or unpushed work. The customer wants to know what similar products exist and where they fall short.

## Method

- **Sources**: first-hand only — makers' official sites, official documentation, and source repositories (README, documentation file, release pages). No reviews, forums or third-party articles were used as evidence. Web search was used only to locate official pages.
- **Size**: five products, chosen to cover both halves of the question.
  - Graph visualizers: SciTools Understand, Sourcetrail, code-review-graph.
  - Agent-change / diff review: Zed, Conductor.
- **Reading method**: pages on `scitools.com`, `docs.scitools.com` and `blog.scitools.com` were downloaded and read as plain text. Pages on `github.com`, `zed.dev` and `conductor.build` were read through a fetch tool that returns extracted passages rather than the full page; quotations from those pages are as returned by that tool. Very long pages were read in part (see Limitations).
- **Wording rule**: "not stated by the maker" means the pages read do not address the criterion. It does not mean the product lacks the capability.
- **Versions**: as stated by the sources on the access date.

## Findings

### 1. SciTools Understand (commercial desktop application)

Version: "Understand 8.0 release — Released May 13, 2026 · Build 1253" [U6]. Runs on Windows, macOS, Linux [U3]. The maker's site also lists a VS Code extension, a command line / Python API, and an MCP server for coding agents [U1].

- **Language coverage.** Site: "15+ languages, including the ones nobody else parses" [U1]. Documentation table: Ada, Assembly, C / C++ (incl. Objective-C, CUDA), C#, Fortran, Java, JOVIAL, Pascal / Delphi, Python, Rust, VHDL, Visual Basic, Web (HTML, CSS, JavaScript, TypeScript, PHP, XML) [U3]. Rust was added in 8.0 [U6]. Several languages can be combined in one project [U3].
- **Speed on large repositories.** No timing figures. Guidance: "about 1 GB of RAM per million lines of code is a good rule of thumb" [U3]; "For extremely large projects (on the order of 8 million source lines or more), parsing in the GUI is inefficient. Use the `und` command-line parser to run parsing in batch, and schedule it overnight or during off-hours" [U4]. For C/C++, "Strict mode is the most accurate but the slowest; Fuzzy mode is much faster at some cost to precision" [U4]. Marketing page: "See the big picture, even in millions of lines of code", with a "1.2M Lines of code analyzed" figure beside an example graph [U2].
- **Dependency-direction filtering.** Stated. "Depends On — Outgoing dependencies", "Depended On By — Incoming dependencies" for a file or architecture; "Called By" / "Calls" for functions; "Butterfly" shows both directions [U7]. Dependencies are aggregated at three levels: file, class, architecture [U5]. "Each dependency edge remembers the exact references that caused it, so you can always drill from an edge down to the lines of code behind it" [U5]. Graph variants include "Cluster — Groups nodes into collapsible clusters — good for large graphs" and "Internal — Restricts to relationships within the selected scope" [U8]. The marketing page mentions "Node options, depth limits and legends" [U2]. Level of detail tied to zoom: not stated by the maker.
- **Highlighting of changed parts in the graph.** Stated, against a stored baseline. "Graphs offer Compare variants that draw both versions at once, with added/removed/modified entities and references color-coded — most default graphs have one" [U9]. The baseline is a "comparison database": an existing project or one created "from a specific Git commit" [U9][U11]. Graphs "always reflect your most recent analysis" [U8]. Live update while files change, and highlighting of uncommitted work without setting up a comparison database: not stated by the maker. Agent-specific change tracking: not stated by the maker.
- **Diff view.** A "Changed Entities Locator" lists entities as Added / Removed / Changed with line-churn columns; "Only entities with a source body are compared" [U9]. A "Changes Treemap paints one box per changed entity, sized and coloured by how much it changed"; "Selecting a changed entity opens the side-by-side diff of its old and new source" [U9]. A graph's Compare variant shows "Previous/Current source side by side" below the diagram [U9]. File history: "a side-by-side diff with the older version on the left and the newer on the right", with "word-level highlighting, the radar scrollbar, and Next/Previous Difference"; "A working-tree entry appears as Uncommitted Changes" in a file's history list [U10]. A single view of all uncommitted or unpushed changes across the project: not stated by the maker.

### 2. Sourcetrail (open source, archived)

Version: latest release "Sourcetrail 2021.4.19", dated 30 November on the release page (year not shown on the page) [S3]. "This repository was archived by the owner on Dec 14, 2021. It is now read-only." [S1]

- **Language coverage.** "Sourcetrail currently supports the languages C/C++, Java and Python" [S2].
- **Speed on large repositories.** Not stated by the maker in the pages read. Related statements only: a setting to "Define how many parallel threads are used during indexing"; skipping system headers or external frameworks "will significantly improve the overall indexing performance"; Python shallow indexing is "much faster than in-depth indexing" [S2].
- **Dependency-direction filtering.** Stated. The graph view "focuses on the currently selected symbol and directly shows all incoming and outgoing dependencies to other symbols" [S2]. A Custom Trail dialog has modes "To Target Symbol", "All Referenced", "All Referencing", with node-type and edge-type filters; the toolbar can display "whole call graphs, inheritance chains or include trees" [S2]. Zoom by Ctrl/Cmd + scroll [S2]. Nodes with members can be expanded and edges are bundled [S2]. Level of detail tied to zoom: not stated by the maker.
- **Highlighting of changed parts in the graph.** Not stated by the maker. The documentation read does not mention Git or diffs. Changed files are handled only for re-indexing: refresh "will check all indexed source files for updates and reindex the ones that changed and their depending ones" [S2].
- **Diff view.** Not stated by the maker (none described) [S2].

### 3. code-review-graph (open source, MIT)

Version: v2.4.0, release page dated 11 November, changelog entry dated 2026-11-10 [C2]. Self-description: "A local code knowledge graph that gives AI coding tools precise review context over MCP." [C1]

- **Language coverage.** No total count stated. Listed by name: Python, JavaScript/TypeScript/TSX, Go, Rust, Java, C/C++, C#, Ruby, Kotlin, Swift, PHP, Scala, Dart, Elixir, Terraform/OpenTofu, plus Jupyter and Databricks notebooks, Vue/Svelte, HTML and Liquid templates. Parsing uses "Tree-sitter where a grammar exists and targeted fallbacks elsewhere." [C1]
- **Speed on large repositories.** "a cold build of a ~3,000-file repository took about 40 seconds." "On a ~3,000-file project (django) a two-file edit re-indexes in about 2.5 seconds on the path the hooks use." [C1] Figures for larger repositories, and rendering speed of the graph view: not stated by the maker.
- **Dependency-direction filtering.** Stated for queries: "Callers, callees, tests, imports, inheritance, and `path_to` between two symbols"; "Blast radius of changed files" [C1]. In the visual graph: "D3.js force-directed graph with search, community legend toggles and degree-scaled nodes, plus a neighbourhood view seeded from a symbol, file, flow or change" [C1]. A direction filter inside the visual graph, zoom behaviour, and level of detail tied to zoom: not stated by the maker.
- **Highlighting of changed parts in the graph.** Partly stated. `detect_changes` "maps diffs to affected functions, YAML and JSON paths, flows and test gaps"; the neighbourhood view can be seeded "from a ... change" [C1]. "In a repository with one commit or none, the default base reviews uncommitted and new files instead"; `detect-changes --base` compares against the merge base of a branch and HEAD [C1]. Updating: "Editor hooks, git hooks (pre-commit, post-checkout, post-merge, post-rewrite) and watch mode trigger incremental updates"; "the daemon watches your repositories and updates their graphs" [C1]. Whether changed nodes are visually marked in the graph, and whether an open graph view refreshes live: not stated by the maker.
- **Diff view.** Not stated by the maker (none described). The output is impact and risk information for an AI tool, not a diff display [C1].
- **Limitations stated by the author.** "Impact analysis is conservative. It flags files that might be affected, which means false positives in large dependency graphs." "Entry-point detection is strongest for Python and PHP/Laravel. JavaScript and Go flow detection needs work." [C1]

### 4. Zed (code editor with agent panel)

Version: latest stable v1.28.1, release page dated 11 November (year not shown on the page) [Z4].

- **Language coverage (editor, not graph).** "Zed supports hundreds of programming languages and text formats." "Some work out-of-the-box and others rely on 3rd party extensions." [Z5]
- **Speed on large repositories.** Not stated by the maker in the pages read.
- **Dependency graph and direction filtering.** Not stated by the maker; no dependency-graph view is described in the pages read. (The release notes mention a "Git Graph", which concerns commits and refs [Z4].)
- **Highlighting of changed parts.** In files and lists, not in a graph. For agent edits "the panel will surface which files, how many of them, and how many lines have been edited" [Z1]. "Edit diffs can also appear inline in individual files", enabled by `agent.single_file_review`; "This temporarily overrides the buffer's git diff while review is active." [Z1]
- **Diff view.** Agent review: the Review Changes button "opens a special multi-buffer tab with all changes"; "You can accept or reject each individual change hunk, or the whole set of changes made by the agent." [Z1] Git: "You can see all of the changes captured by Git in Zed by opening the Project Diff"; "You can stage or unstage each hunk as well as a whole file" [Z2]. "Zed displays diffs in two modes: split (side-by-side comparison) or unified (inline changes)." "Split view is the default." "By default, Zed highlights changed words within modified lines" [Z2]. Per-file history opens "a diff view filtered to show only the changes made to that file in that commit" [Z2]. A view of unpushed commits or a branch-versus-remote diff: not stated by the maker in the pages read.
- **Agents covered.** Zed's own agent, and external agents "that integrate with Zed through the Agent Client Protocol (ACP)"; "Common External Agents include" Claude, Codex, OpenCode, Copilot, Cursor, Pi Coding Agent; Gemini CLI has its own section [Z3]. Whether the review multibuffer behaves identically for external agents: not stated by the maker in the pages read. Changes made by an agent running outside Zed: not addressed in the pages read.

### 5. Conductor (macOS application for running coding agents in parallel)

Version: 0.94.2, November 13, 2026 [K5].

- **Language coverage.** Not stated by the maker; the product is not a code-analysis tool. Agents: "Conductor lets you run Claude Code, Codex, Cursor, and OpenCode in parallel." [K1] Platform: Mac [K1].
- **Speed on large repositories.** Not stated by the maker.
- **Dependency graph and direction filtering.** Not stated by the maker; no graph view is described.
- **Highlighting of changed parts.** Per workspace, as a file list: "Use the file list to move between changed files." [K2] Each task gets its own workspace, branch, files, terminal and diff [K1]. Graph highlighting: none described. Live updating of the diff while an agent works: not stated by the maker.
- **Diff view.** "The Diff Viewer shows the code changes in a workspace." "Use unified diff when you want the old and new code in one column." "Use commit filtering when you need to review one commit at a time." "Comments can point at changed lines, so the agent gets more precise context than it would from a general chat message." [K2] "Inline comments become composer attachments that you can send back to the agent that made the change." [K3] Files can be reverted and GitHub review threads resolved from the review flow [K4]. Changelog entry titles include "0.84.0: Edit files directly in diffs" (September 2, 2026) and "0.22.0: Code Review and Historical Diffs" (November 12, 2025) [K5]. What the diff is compared against (base branch, uncommitted, unpushed): not stated by the maker in the pages read; a "Checks" tab lists "Git status" without describing its content [K3][K4].

### Comparison

"n/s" = not stated by the maker in the pages read.

| Criterion | Understand 8.0 | Sourcetrail 2021.4.19 | code-review-graph 2.4.0 | Zed 1.28.1 | Conductor 0.94.2 |
|---|---|---|---|---|---|
| Kind | Commercial desktop analyzer | Open-source desktop explorer, archived 2021 | Open-source local graph for AI tools, HTML graph export | Editor with agent panel | Mac app running agents in parallel |
| Languages | 14 families listed; "15+" claimed | C/C++, Java, Python | About 20 named, no count given | "hundreds" (editing, not graph) | n/s (not an analyzer) |
| Speed on large repos | ~1 GB RAM per million lines; CLI parsing advised at ~8M lines; no timings | n/s | ~40 s cold build, ~2.5 s re-index, ~3,000 files | n/s | n/s |
| "Depends on" / "depended on by" | Yes: both graphs, plus Butterfly; file, class, architecture levels | Yes: incoming and outgoing around selected symbol; "All Referenced" / "All Referencing" trails | Yes as queries (callers, callees, imports, blast radius); in the visual graph n/s | No graph described | No graph described |
| Zoomable graph | Interactive graph; collapsible clusters; zoom-tied detail n/s | Zoom stated; zoom-tied detail n/s | Force-directed graph; zoom n/s | — | — |
| Changed parts highlighted in graph | Yes, Compare variants vs. comparison database (e.g. Git commit); live / uncommitted n/s | n/s | View can be seeded from a change; visual marking n/s; hooks and watch mode update the graph data | Not in a graph; inline and file-list | Not in a graph; file list |
| Diff view | Side-by-side, word-level, changed-entity list, treemap; project-wide uncommitted view n/s | None described | None described | Multibuffer of all agent changes, hunk accept/reject; Project Diff split or unified, word-level | Unified mode, commit filter, line comments to agent, editing in diff; comparison base n/s |
| Unpushed work shown | n/s | n/s | n/s | n/s | n/s |

## Limitations

- **Five products only.** Not examined: CodeCharta, Sonargraph / Structure101, NDepend, dependency-cruiser, Emerge, GitNexus (its README was opened during selection but it was not taken into the five), Depwire, Codite, Graphify, GitCortex, Graph-It-Live, the Claude Code and Codex desktop applications, Cursor, GitButler, Vibe Kanban, Sculptor, and CodeSee.
- **Pages that refused the fetch tool.** `scitools.com`, `docs.scitools.com` returned HTTP 403 to the fetch tool; they were then downloaded directly and read as plain text. No page relied upon remained unread.
- **Pages read in part.** Sourcetrail's documentation file is about 134,000 characters; the first 100,000 were read. Zed and Conductor documentation was read page by page for the pages listed in References only; other pages of those sites (for example Zed pages on checkpoints, branch diffs, or worktrees; Conductor's workspaces-and-branches page) were not read, so "not stated" for those two products is limited to the listed pages.
- **Understand graph catalog not read.** The statement that Compare variants exist for "most default graphs" is the maker's general statement; whether the Depends On / Depended On By graphs specifically have a Compare variant was not confirmed from the catalog.
- **Release years.** The Sourcetrail and Zed release pages showed day and month without year.
- **Criteria first-hand sources did not answer.**
  - Speed on large repositories: no figures for Sourcetrail, Zed, Conductor; no timings for Understand; nothing above ~3,000 files for code-review-graph.
  - Level of detail tied to zoom: not addressed by any of the five.
  - Live highlighting of agent changes in a dependency graph: not addressed by any of the five.
  - Unpushed (committed but not pushed) work as a reviewable set: not addressed by any of the five.
  - Diff comparison base in Conductor; visual marking of changed nodes in code-review-graph.
- **Diff "quality".** Reported only as documented features. No product was installed or run; nothing here is an observation of actual behaviour or performance.

## References

All accessed 2026-11-14.

SciTools Understand
- [U1] SciTools home page — https://scitools.com/
- [U2] "Code Dependency & Call Graphs" — https://scitools.com/graphs
- [U3] "Which languages, compilers, and OSes are supported?" (last update August 24, 2026) — https://docs.scitools.com/help/getting-started/supported-languages.html
- [U4] "Performance on a large codebase" (last update July 28, 2026) — https://docs.scitools.com/help/troubleshooting/performance-large-codebase.html
- [U5] "What are dependencies & how are they determined?" — https://docs.scitools.com/help/dependencies/what-are-dependencies.html
- [U6] "Understand 8.0 release" (released May 13, 2026, build 1253) — https://docs.scitools.com/help/release-notes/releases/understand-8-0.html
- [U7] "Which graph should I use?" (last update July 31, 2026) — https://docs.scitools.com/help/graphs/which-graph.html
- [U8] "Open a graph & choose a variant" (last update July 31, 2026) — https://docs.scitools.com/help/graphs/open-a-graph.html
- [U9] "Compare two versions of a project" (last update September 24, 2026) — https://docs.scitools.com/help/compare/compare-project-versions.html
- [U10] "Git blame & file history in the editor" (last update August 21, 2026) — https://docs.scitools.com/help/compare/git-blame-history.html
- [U11] "Git Comparison Projects", SciTools Blog — https://blog.scitools.com/git-comparison-projects/

Sourcetrail
- [S1] Repository and README — https://github.com/CoatiSoftware/Sourcetrail
- [S2] DOCUMENTATION.md (first 100,000 characters) — https://github.com/CoatiSoftware/Sourcetrail/blob/master/DOCUMENTATION.md
- [S3] Releases — https://github.com/CoatiSoftware/Sourcetrail/releases

code-review-graph
- [C1] Repository and README — https://github.com/tirth8205/code-review-graph and https://github.com/tirth8205/code-review-graph/blob/main/README.md
- [C2] Releases — https://github.com/tirth8205/code-review-graph/releases

Zed
- [Z1] "Agent Panel" documentation — https://zed.dev/docs/ai/agent-panel
- [Z2] "Git" documentation — https://zed.dev/docs/git
- [Z3] "External Agents" documentation — https://zed.dev/docs/ai/external-agents
- [Z4] Latest release (v1.28.1) — https://github.com/zed-industries/zed/releases/latest
- [Z5] "Languages" documentation — https://zed.dev/docs/languages

Conductor
- [K1] Documentation introduction — https://www.conductor.build/docs/
- [K2] "Diff Viewer" reference — https://www.conductor.build/docs/reference/diff-viewer
- [K3] "Workflow" concept page — https://www.conductor.build/docs/concepts/workflow
- [K4] "Review and merge a workspace" guide and "Checks" reference — https://www.conductor.build/docs/guides/review-and-merge and https://www.conductor.build/docs/reference/checks
- [K5] Changelog — https://www.conductor.build/changelog
