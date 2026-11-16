# Agent instructions

## Branching
- Strategy: trunk-based development
- Trunk: `main`

## Architecture
Read `DDD-CleanArchitecture-Guidelines.md` before planning, writing or reviewing code. It binds this project; its MUST rules are not negotiable. The decisions below override its DEFAULTs or fill its gaps.

### Decisions
- **Crates.** `domain`, `use_cases`, `adapters`, `app`. `adapters` and `app` are both the outermost ring. Everything platform dependent lives in `adapters`: UI, OS dialogs, file system, language support. `app` is `main` plus wiring.
- **Errors are return values** (`Result`), in every crate. Input errors go back to `app`, which shows them in a message box. Why: the guidelines allow one style per project, and Rust has no exceptions.
- **Use case = command + use case.** The command is plain data named as a verb (`SelectRepository`); `<Command>UseCase` holds the ports and runs it in `handle`. "UseCase", where the guidelines say "Handler": the user's choice.
- **Ports live in `use_cases`, adapters implement them.** Input ports ask for data (`RepositorySelector`). Output ports are Clean Architecture presenters: `<Thing>Presenter::present(<Thing>Dto)` plus one method per other outcome (`selection_canceled`). Use cases return nothing but the input error; every outcome goes through a presenter. DTOs carry plain data, never domain objects. Why: the guidelines say nothing about presenters.
- **Domain events stay inside `use_cases`.** The aggregate records them; separate handlers in `use_cases` react; use cases are short-lived and subscribe to nothing. `app` wires which handler reacts to which event. Only plain data leaves through ports.
- **UI stack:** egui + eframe (wgpu) for windows, `rfd` for OS dialogs. Linux and Windows are both required.

### Tests
- Architecture rules: cargo-deny, one config per inner crate in `architecture/`.
- UI: `egui_kittest`, with stub implementations of the ports. OS dialogs and `main` are thin wrappers, checked by hand.

## Code
Code reads like prose where sensible: small methods (up to about 25 lines), one level of abstraction per method, names from `docs/contexts/*/glossary.md`. Review for readability first.

## Checks
`mise run check` runs format, architecture and tests; CI and the pre-push hook run the same. After cloning, run `mise run install-hooks` once.
