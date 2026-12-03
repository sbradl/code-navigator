# Agent instructions

## Branching
- Strategy: trunk-based development
- Trunk: `main`

## Architecture
Read `DDD-CleanArchitecture-Guidelines.md` before planning, writing or reviewing code. It binds this project; its MUST rules are not negotiable, except the two retired below. The decisions below override its DEFAULTs or fill its gaps.

### Retired guideline rules
The app is small; adapting languages easily matters more than strict layering.
- §1.2 "the domain has zero package references": `use_cases` may use crates, but no UI or OS-dialog crates.
- §5.2 "a command returns nothing or the new ID": use cases return their result.

### Decisions
- **Crates.** `use_cases` (use cases, services, ports, language support) and `app` (UI, adapters, `main`, wiring). `app` depends on `use_cases`, never the other way round.
- **Language support lives in `use_cases`.** One shared walk visits directories and files; each language is a visitor that only receives them. Directory and file are small interfaces in `use_cases`; their implementations live in `app` and come from the file system adapter.
- **The graph is a read-only scan result, not an aggregate.** It has no commands and no rules to protect, so its fields may be public and the aggregate encapsulation rules (§4.3) do not apply. If the developer ever changes the graph through commands, it becomes an aggregate.
- **Errors are return values** (`Result`), in every crate. Input errors go back to `app`, which shows them in a message box. Why: the guidelines allow one style per project, and Rust has no exceptions.
- **Use cases.** `<Name>UseCase` holds the ports and runs in `handle`, which returns the result (`Option` for a canceled selection, `Result` for an input error). "UseCase", where the guidelines say "Handler": the user's choice.
- **Ports live in `use_cases`, `app` implements them.** Ports ask for data (`RepositorySelector`).
- **Domain events stay inside `use_cases`.** The aggregate records them; separate handlers in `use_cases` react; use cases are short-lived and subscribe to nothing. `app` wires which handler reacts to which event.
- **UI stack:** egui + eframe (wgpu) for windows, `rfd` for OS dialogs. Linux and Windows are both required.

### Tests
- Architecture rules: cargo-deny, `architecture/use_cases.toml` bans UI and OS-dialog crates from `use_cases`.
- UI: `egui_kittest`, with stub implementations of the ports. OS dialogs and `main` are thin wrappers, checked by hand.

## Code
Code reads like prose where sensible: small methods (up to about 25 lines), one level of abstraction per method, names from `docs/contexts/*/glossary.md`. Review for readability first.

## Checks
`mise run check` runs format, architecture and tests; CI and the pre-push hook run the same. After cloning, run `mise run install-hooks` once.

## Releases
Push a tag `vX.Y.Z` on a green `main` commit: the `build` workflow publishes a GitHub release with the Linux and Windows binaries, and notes from the English `CHANGELOG.json` entries new or reworded since the previous tag (`mise run release-notes`).
