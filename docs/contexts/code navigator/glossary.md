# Glossary: code navigator

| Term | Definition | Replaces |
|---|---|---|
| repository | The thing the developer selects: a local folder under git. Named so that it is clear a repo like git is needed. | code repository, code base, codebase, repo, directory |
| graph | What the app shows: made of nodes; nodes have dependencies and children. | map |
| node | An element of the graph. Has dependencies and children. | project, solution, source construct, construct |
| dependency | A drawn line in the graph between nodes. A thick one means many dependencies between only a few nodes. A method call is a specific dependency. | line, arrow |
| incoming dependencies | Many nodes depend on that node. | incoming lines |
| zoom | Drilling down to child nodes to see more detail, or the other way round. | |
| highlight | Visually marking nodes. There can be different reasons why a node is highlighted. | |
| reference commit | The commit the diff compares against: the last commit, the state of the last push, or a specific commit. The developer chooses it. | pending, chosen commit |
| diff | The changes compared to the reference commit. | |
| follow changes | A mode: the graph shows only the changed nodes and zooms smoothly to keep them all in view whenever the diff changes. In between, the developer zooms freely. On from the start; with nothing changed, the whole graph shows. | |
| source location | Filename, class name, method name and line number. | exact spot, location, line (in code) |
| agent | An AI agent. | |
| developer | The person using the app. | user, code reviewer |
| editor | An external tool to view and change code. Covers IDEs. | IDE |
| code | The source code within a repository. | |
| editor opened | The external tool has been opened. | |

Not glossary terms (language- or architecture-specific): solution, project, layers.
Not glossary terms (technical): app (the word used in conversation for the product); directory, file (the file system tree the shared walk hands to the language visitors, never shown to the developer; "directory" for the repository itself stays replaced).
