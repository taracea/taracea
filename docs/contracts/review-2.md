# Review 2 — changes and pending items

Second guided pass, after Phase 0 was accepted. It does not reopen the first
tour: it verifies what changed between `8518ab5` and `f0f5ff0`, closes the
Rust/API names left open by TN.1–TN.9, and reviews every pending item with its
trigger.

**Status:** open · 2026-12-14 · baseline `f0f5ff0`

## Scope

- verify the changes applied after the first tour;
- close the remaining names in [naming.md](naming.md) as **TN.10**;
- review the open and deferred items in [open-items.md](open-items.md);
- leave the contracts, the register and the naming registry consistent.

A stop is accepted (A), changed (C) or deferred (D). A change reopens the
related contract section; it does not silently edit an accepted decision.

## Part A — Applied changes

| # | Stop | What changed | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| R2.1 | Host features and layers | `HostFeatures` with five flags; framework, host and platform separated. | Is the three-layer model reflected in every contract and host doc? | OI-46, OI-51 | A · 2026-12-14 |
| R2.2 | Host behavior | Reserved chords, undo as a chord, keyboard scrolling, key warning, 16 ms budget. | Are the new host rules consistent with the input table and `data.md`? | OI-15, OI-19, OI-20 | A · 2026-12-14: input table fixed |
| R2.3 | Roadmap and versioning | Tree limits in Phase 1, `cargo component` in Phase 1, versioned DoD, `0.1.0`–`0.5.0`. | Do the phases, the README and the release plan agree? | OI-32, OI-41, OI-57 | A · 2026-12-14 |
| R2.4 | Risks and triggers | Measurable pivot triggers; stale decisions removed. | Is every trigger testable, and did any accepted decision get lost? | OI-30 | A · 2026-12-14 |
| R2.5 | Operations and scaffold | Scaffold rewrite, `taracea-abi` as bindings, CI gate, governance, apps. | Is the execution plan consistent across roadmap, README and register? | OI-34, OI-35, OI-37, OI-40 | A · 2026-12-14 |
| R2.6 | ABI spelling | `@1` as the major family; `1.0.0` as the concrete package. | Is the shorthand defined once and used without ambiguity? | OI-55, OI-57 | A · 2026-12-14: glossary added |
| R2.7 | Closure and hygiene | Statuses, links, WIT validation, README, review summary. | Is anything still marked draft, or pointing at a superseded decision? | — | A · 2026-12-14: P0 sentence fixed |

## Part B — TN.10 names

| # | Stop | Names to close | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| R2.8 | Core types | `App`, `Context`, `Update`, `Tree`, `Node`, `NodeId`, `NodeState`, `Props`, `Kind`, `Role`, `Element` | Are the type names final, and is `Update` distinct from `App::update`? | OI-55 | A · 2026-12-14: `Update` documented as ABI result |
| R2.9 | Members, events, effects | `view`, `update`, `change`, `submit`, `focus`/`blur`, `pointer`, `context`, `result`, `call`, `focus`, `scroll_to`, `notify`, `clipboard`, `dialog`, `schedule` | Do the verbs describe the action, and are event/effect collisions acceptable? | OI-55 | A · 2026-12-14: `focus` event vs effect documented |
| R2.10 | Kinds, roles, props | `container`, `row`, `column`, `spacer`, `text`, `heading`, `button`, `textbox`, `table`, `tablist`, `action`, `label`, `value`, `overflow` | Do the kinds and props match the roles and the builder? | OI-55 | A · 2026-12-14 |
| R2.11 | Crates, hosts, CLI, platform | `taracea-core`, `taracea-layout`, `taracea-abi`, `taracea-conformance`, hosts, CLI package and binaries, verbs, platform names | Is the CLI one package with two binaries, and are host crates uniform? | OI-34, OI-55 | A · 2026-12-14: `taracea-cli` + `taracea-host-*` |

## Part C — Pending items

| # | Stop | What remains | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| R2.12 | Text and input | IME edge cases; paste limits. | Close paste now with a plain-text 1 MiB cap, and keep IME for the hosts? | OI-28, OI-29 | A / C / D |
| R2.13 | Context, events, clipboard | `Context` 1.1 fields; future events; TUI clipboard. | Are the 1.1 triggers still right, and does TUI clipboard stay conditional on OSC 52? | OI-46, OI-47, OI-51 | A / C / D |
| R2.14 | Namespace and legal | Domains; trademark; derived names. | Defer domains, search the mark before commercial use, and stop reserving names we do not ship? | OI-38, OI-54, OI-56 | A / C / D |
| R2.15 | Deferred list | 13 deferred items and their triggers. | Is any trigger now wrong, or should any item be closed or dropped? | OI-13, 17, 21, 22, 23, 27, 30, 31, 33, 49, 50, 52 | A / C / D |
| R2.16 | Migration and release | `0.0.1` → `0.1.0`; scaffold execution; published ABI string. | Is folding the migration into `0.1.0` the right plan, and what lands before it? | OI-57 | A / C / D |

## Part D — Closing

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| R2.17 | Final consistency | Links, WIT, statuses, register and naming registry agree. | Is the repository green and internally consistent? | — | A / C / D |
| R2.18 | Acceptance | Closing this tour accepts TN.10 and the pending plans. | Do you accept the block, or stop at a specific item? | OI-55 | A / C / D |

## Current findings

These are the concrete issues found while preparing the tour; each is resolved in
its stop.

**Resolved in Part A**

1. Input table: `Home`/`End` appeared twice with a focused text input.
2. ABI shorthand: `@1` was used as “the component world” without one definition.
3. P0 sentence in `contracts/README.md` claimed it gates Phase 1 alone.

**Resolved in Part B**

4. The stale note that the ABI export is `event`; it is `dispatch`.
5. `Update` is now documented as the ABI result, distinct from `App::update`.
6. The CLI is `taracea-cli` with `taracea` and `cargo-taracea` binaries; hosts are
   uniform `taracea-host-{tui,web,desktop,headless}`.

**Open for Part C**

No naming issues remain. The pending items are product, security and platform
decisions with triggers.
