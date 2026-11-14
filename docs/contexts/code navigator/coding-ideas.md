# Coding ideas: code navigator

| Concept | Building block | Why (trigger) |
|---|---|---|
| node | Entity | Stays "that node" while the code under it changes; has a lifecycle (appears, gets children, disappears). |
| graph (nodes and their dependencies) | Aggregate | A cluster sharing a rule that must hold as a whole: a dependency's count is accumulated from the children. |
| graph creation from a repository | Factory | Creation is complicated (.net and angular mixed, the folder structure decides where they sit) and reveals too much inner structure. |
| dependency | Value object | Matters only for its attributes: from, to, kind, count. |
| source location | Value object | Only attributes matter: file, class, method, line number. |
| reference commit | Value object | Only the commit it names matters; changing it replaces it. |
| diff | Value object | Only its content matters: the changes against a reference commit. |
| highlight | Value object | Only attributes matter: node and reason. |
| editor (preset or custom) | Value object | Only attributes matter: how to open a source location. |
| code changed | Domain event | Something happened that the developer cares about: an agent or a developer changed code, by editing or by git actions like pulling. |
| repository selected | Domain event | Something happened that the developer cares about: the graph gets shown with the top-level nodes. |
| editor opened | Domain event | Something happened that the developer cares about: the external tool has been opened at the source location of the selected node. |
| finding dependencies between angular nodes | Service | A significant process (web-api calls, websockets) that is no natural responsibility of a node or dependency. |

Note: the building block "Repository" is not needed; "repository" in this context is the git one.
