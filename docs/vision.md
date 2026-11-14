# Code Navigator

A live, zoomable graph of your repository that shows where it changed and what changed, whether an agent or you made the change.

## Why it exists

When agents write the code, the developer loses the picture of the repository.

- **The structure fades from view.** After a few sessions it is no longer clear what state the repository is in.
- **Unexpected changes go unnoticed.** An agent changes something in a place you would not expect, and you see it too late or not at all.
- **The repository deteriorates** as a result, one unnoticed change at a time.

Today's tools don't close the gap:

- The agent's built-in diffs scroll by too fast or show only part of the change.
- Good diff viewers exist, but only as a separate tool or inside an editor, and not every editor has a good one.
- Dependency graphs are missing from many editors, or very slow.

## Who it's for

- **Mainly:** developers who work with AI coding agents.
- **Also:** any developer in any project. The graph is useful without AI.

## What it does

- Shows the repository as a zoomable graph of its parts and how they depend on each other, in many languages.
- Lets you narrow the graph to what matters right now.
- Shows where changes against the reference commit sit in the graph and what they changed, live.
- Points out signs of deterioration.

## What sets it apart

- Structure and change in one place: you see where a change sits, not only its lines.
- Live: unexpected changes show up the moment they happen.
- Independent of your editor and its language support.
- Fast enough to keep open.

## What it won't be

- **An editor.** You never change code inside it.
- **A git client.** No committing, pushing or branching.
- **An agent chat replacement.** Day-to-day work with agents stays where it is.
- **A history browser.** Older history stays with git tools and agents.

## Appendix

Similar products, from the makers' own material (accessed 2026-11-14). Nothing was installed or run. Full note with all references: [research/codebase-visualization-tools.md](research/codebase-visualization-tools.md).

| Product | What it offers | What Code Navigator should do better |
|---|---|---|
| [SciTools Understand 8.0](https://scitools.com/graphs) | Dependency graphs for 14 language families; "depends on / depended on by"; colours changed entities against a stored baseline built from a commit; side-by-side diff | Show changes against a reference commit live, with no baseline to build first |
| [Sourcetrail 2021.4.19](https://github.com/CoatiSoftware/Sourcetrail) | Graph for C/C++, Java, Python; incoming and outgoing dependencies of a symbol; archived December 2021 | Cover many languages; show changes and diffs |
| [code-review-graph 2.4.0](https://github.com/tirth8205/code-review-graph) | About 20 languages; caller/callee queries; graph view seeded from a change; no diff view | Narrow by dependency direction inside the graph; add a readable diff |
| [Zed 1.28.1](https://zed.dev/docs/ai/agent-panel) | Review of agent edits with accept/reject per hunk; diff of git changes; no dependency graph | Show where a change sits in the structure |
| [Conductor 0.94.2](https://www.conductor.build/docs/reference/diff-viewer) | Diff viewer per agent workspace with comments sent back to the agent; no dependency graph | Show where a change sits in the structure |

None of the five documents detail tied to zoom level, live highlighting of changes in a graph, or unpushed work as a reviewable set.
