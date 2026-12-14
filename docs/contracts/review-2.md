# Review 2 — changes and pending items

Second guided pass, after Phase 0 was accepted. It does not reopen the first
tour: it verifies what changed between `8518ab5` and `f0f5ff0`, closes the
Rust/API names left open by TN.1–TN.9, and reviews every pending item with its
trigger.

**Status:** closed · 2026-12-14 · baseline `f0f5ff0` · audit closed (A1 + B–H applied)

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
| R2.3 | Roadmap and versioning | Tree limits in Phase 1, `cargo component` in Phase 1, versioned DoD, `0.1.0`–`0.5.0`. | Do the phases, the README and the release plan agree? | OI-32, OI-41, OI-57 | A · 2026-12-14: audit extends to `0.7.0` |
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
| R2.12 | Text and input | IME edge cases; paste limits. | Close paste now with a plain-text 1 MiB cap, and keep IME for the hosts? | OI-28, OI-29 | A · 2026-12-14: paste accepted; IME deferred |
| R2.13 | Context, events, clipboard | `Context` 1.1 fields; future events; TUI clipboard. | Are the 1.1 triggers still right, and does TUI clipboard stay conditional on OSC 52? | OI-46, OI-47, OI-51 | A · 2026-12-14: deferred with triggers |
| R2.14 | Namespace and legal | Domains; trademark; derived names. | Defer domains, search the mark before commercial use, and stop reserving names we do not ship? | OI-38, OI-54, OI-56 | A · 2026-12-14: no reservation |
| R2.15 | Deferred list | 13 deferred items and their triggers. | Is any trigger now wrong, or should any item be closed or dropped? | OI-13, 17, 21, 22, 23, 27, 30, 31, 33, 49, 50, 52 | A · 2026-12-14: triggers stand |
| R2.16 | Migration and release | `0.0.1` → `0.1.0`; scaffold execution; published ABI string. | Is folding the migration into `0.1.0` the right plan, and what lands before it? | OI-57 | A · 2026-12-14: fold into `0.1.0` |

## Part D — Closing

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| R2.17 | Final consistency | Links, WIT, statuses, register and naming registry agree. | Is the repository green and internally consistent? | — | A · 2026-12-14: links, WIT and register green |
| R2.18 | Acceptance | Closing this tour accepts TN.10 and the pending plans. | Do you accept the block, or stop at a specific item? | OI-55 | A · 2026-12-14: closed |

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

## Annex — audit findings (resolved 2026-12-14)

**Resolution.** A1 and B–H were accepted and applied on 2026-12-14. The findings
below are kept as the audit record.

- **A1:** broker in Phase 3, hardening in Phase 6, V1 at `0.7.0`.
- **B:** typed fields and variants, “validator”, namespace/world/major.
- **C:** target resolution defined in `host.md`.
- **D:** the app's `value` is authoritative after each update.
- **E:** focus reveals the node; TUI reserves one status row.
- **F:** cancel is `Err(Cancelled)`; filters are globs; `schedule` returns empty
  `Ok`.
- **G:** duplicate keys, tabs, rows and request ids are rejected.
- **H:** SHOULD + warning, `label` precedence, clipboard is write + host paste.

The tour is closed; this annex records the audit findings that needed a fix or a
decision. Severity: **high** (contradiction or sequencing error), **medium** (gap
that changes behavior), **low** (wording or cleanup).

### A. Roadmap sequencing — high

- Phase 3's file browser needed `call` and a broker, but the broker was Phase 6.
  Phase 4's dashboard had the same dependency.
- `0.1.0`–`0.5.0` covered Phases 1–5, but Phases 6–7 sat before “After V1”; the
  version plan omitted `0.6.0` and `0.7.0`.

**Proposal.** Put a scripted broker in Phase 1 for effect goldens and a minimal
real broker in Phase 3; keep denial/fuel/epoch/memory hardening in Phase 6.
Define V1 at `0.7.0` (0.6 effects/limits, 0.7 tooling), with the README listing
both. Alternatively, fold Phases 6–7 into earlier phases and keep V1 at `0.5.0`.

### B. Byte-wire leftovers — high

- `data.md` “Compatibility” said new optional props use “mask bits” and that
  “tags” were never reused. There are no masks or tags in typed WIT.
- `data.md` said the accessibility pass was validated by the “tree decoder”; the
  host validates a typed value.
- `abi.md` lifecycle said the host validates “the component world
  `taracea:app/guest@1`”; the concrete type is `taracea:app/guest@1.0.0`.

**Proposal.** Replace mask/tag rules with typed fields and variant cases; use
“validator”; refer to the namespace, world and major.

### C. Pointer target resolution — high

`host.md` lists “target resolution” but does not define hit testing: paint order,
clipping, scroll offsets, overlays, disabled nodes, or how `activate` finds an
actionable ancestor.

**Proposal.** Add a “Target resolution” section: the topmost node in paint order
inside its clip wins; disabled nodes are not activation targets; host overlays
capture input; `activate` walks to the nearest enabled ancestor with an `action`.

### D. Text input reconciliation — medium

The app owns `value`; the host owns the edit buffer. The docs clamp the caret when
the app returns a shorter value, but do not say what happens when the app returns
a different value.

**Proposal.** The app's `value` is authoritative after each update; the host
replaces its edit buffer, clamps caret/selection, and emits no extra `change`.

### E. Focus and TUI status line — medium

- Moving focus does not specify scrolling the focused node into view.
- TUI has a status line, but the docs do not say whether it consumes a row; if it
  overlaps, `Context.viewport` is ambiguous.

**Proposal.** Focus reveals the node with `nearest`; TUI reserves one row and
`Context.viewport` is the content area.

### F. Dialogs and schedules — medium

- `ErrorCode::Cancelled` exists, but cancel is `Ok("false")` or `Ok(empty)`.
- `OpenFile.filters` has no format.
- `schedule` returns a result but no payload is defined.

**Proposal.** Cancel returns `Err(Cancelled)`; filters are glob patterns
(`*.rs`); `schedule` returns `Ok(empty)`.

### G. Validation gaps — medium

- Duplicate keys: the app MUST use unique keys, but the host MAY reject; the
  conformance checklist says reject whole.
- A `tablist` says exactly one tab is selected, but the rule is not in the
  validation list; a row with zero cells is allowed.
- Duplicate in-flight `request` ids are not rejected.

**Proposal.** The host MUST reject duplicate keys, zero or multiple selected tabs,
empty rows, and duplicate request ids.

### H. Accessibility and clipboard wording — medium

- `host.md` says every actionable node MUST have a `label` or `text`, then calls
  an unnamed button a “warning”.
- `label` vs `text` precedence is undefined.
- `clipboard` is described as “read/write”, but the app only writes; reading is
  host-owned paste inside a textbox.

**Proposal.** Use SHOULD + warning in V1; `label` wins over `text` as the
accessible name; describe the feature as “write + host-owned paste”.
