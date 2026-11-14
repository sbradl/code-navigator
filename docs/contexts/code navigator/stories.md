# Stories: code navigator

## Session 1 (Domain Storytelling)

### Story 1: Reviewing dependencies (actor: developer)

1. I open the app.
2. I select a repository, a local folder on my machine. It is mixed with .net and angular.
3. I see all the top-level nodes with their dependencies. Where angular nodes show up depends on the folder structure: sibling to a .net top-level node, or child (sibling of a .net node).
4. I zoom in on one node and see its children.
5. I recognize one node has a big amount of incoming dependencies, meaning many other nodes depend on it. Many dependencies point to it. Variation: one thick dependency, because there are many dependencies between only a few nodes.
6. I read all the node names and recognize a few where I think they should not depend on it. Because I have deeper knowledge about the repository.
7. I zoom further and see the source locations: filenames, class names, method names, line numbers.
8. I open the editor at that source location. The editor is configurable: presets for typical editors, plus custom ones.

Assumption: the app does not know any layers; the judgment in 6 is the developer's.

### Story 2: Following an agent (actor: developer)

Assumption: the repository is already selected, as in story 1.

1. I give the agent an implementation task.
2. I watch the graph for nodes which get highlighted because the agent changed code there. The app actively watches for file changes and highlights the changed nodes.
3. I notice a node where I did not expect the agent to make a change.
4. I zoom down to that location.
5. I let the app show the diff: I click somewhere to show the diff of the current state against the reference commit, or I multiselect nodes to narrow the diff.
6. I decide whether to stop the agent to correct it. I might stop it or let it continue. I stop it in the agent's own terminal, not in the app. If it continues, the highlight stays until I change the reference commit.

## Session 2 (EventStorming)

Events:

- repository selected
- code changed
- editor opened

Timeline: repository selected is always first. Code changed and editor opened follow, independent of each other.

Duplicates: none.

Most significant: all three.

What follows each event:

- repository selected: the graph gets shown with the top-level nodes.
- code changed: the diff against the reference commit is calculated and determines which nodes get highlighted in the graph. Code is changed by agents or developers, either by editing the code or by git actions like pulling.
- editor opened: the editor opens at the source location of the selected node.
