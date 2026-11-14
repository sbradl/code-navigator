# Rules: code navigator

## A node with many incoming dependencies stands out
- Example: many dependencies point to one node; the developer checks whether the nodes depending on it should.
- Example: one thick dependency between two nodes, because there are many dependencies between only a few nodes.

## Where an angular node sits depends on the folder structure
- Example: the angular node is a sibling to a .net top-level node.
- Example: the angular node is a child, a sibling of a .net node.

## Dependencies between angular nodes come from different cues
- Example: the angular app calls a web-api implemented elsewhere.
- Example: the angular app uses a websocket connection.

## The app does not know any layers
- Example: the developer sees a few nodes that should not depend on a busy node. The judgment is the developer's.

## The reference commit decides what the diff includes
- Example: the last commit.
- Example: the state of the last push.
- Example: a specific commit.
- The app is not a history browser; the reference commit only determines the diff.

## A highlight stays until the reference commit changes
- Example: the agent changed code in a node, the developer lets the agent continue; the node stays highlighted.
- A node can be highlighted for different reasons; the agent changing code there is one.
- The diff against the reference commit is calculated and determines what gets highlighted.
- Example: the reference commit is the last commit; the highlighted nodes are probably the uncommitted changes.

## The app watches for file changes
- Example: the agent changes a file; the app highlights the node.

## The diff can be narrowed
- Example: a click shows the diff of the current state against the reference commit.
- Example: the developer multiselects nodes to narrow the diff.

## Stopping the agent happens outside the app
- Example: the developer stops the agent in the agent's own terminal.

## The editor is configurable
- Example: a preset for a typical editor.
- Example: a custom editor the developer adds.

## Code is changed by agents or developers
- Example: an agent or a developer edits the code.
- Example: a git action like pulling changes the code.

## Repository selected is always first
- Example: code changed and editor opened follow it, independent of each other.
