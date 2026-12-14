# Review tour

A guided pass over the whole plan: the design, the ADRs, the five contracts, the
roadmap, the risks and the operations. Read it in order; each stop has one
question and one decision.

**Status:** closed · 2026-12-14 · target: `taracea:app/guest@1` · Phase 0 accepted

## How to use this tour

Mark every row:

- **A** — accept as written;
- **C** — change; write the change in one sentence;
- **D** — defer; write the phase or trigger.

A row without an `OI` is informational or already decided; it needs no mark. Every
decision row points to the [open-items register](open-items.md), which holds the
alternatives and consequences.

Reply with the changed stops only, for example:

```text
T4.4 C: events should carry the old value too
T7.6 D: keyboard scrolling after V1
```

Silence is pending, not acceptance.

## Itinerary

| Part | What it decides | Stops |
| --- | --- | --- |
| 1 | Name and namespace | T1.1–T1.3 |
| 2 | The three ADRs | T2.1–T2.3 |
| 2.5 | Names across the ABI and API | TN.1–TN.9 |
| 3 | The app ↔ host ABI | T3.0–T3.11 |
| 4 | The data model | T4.1–T4.14 |
| 5 | Goldens and validation | T5.1–T5.7 |
| 6 | Shared geometry | T6.1–T6.8 |
| 7 | The host interpreter | T7.1–T7.12 |
| 8 | The roadmap | T8.1–T8.10 |
| 9 | Risks and pivots | T9.1–T9.7 |
| 10 | Operations and release | T10.1–T10.7 |
| 11 | Closing the review | T11.1–T11.3 |

---

## Part 1 — Name and namespace

**What this part decides.** Whether the identity of the project is stable enough
to stop revisiting. The name is already accepted; the remaining risk is namespace
and domain.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T1.1 | Name **Taracea** | Marquetry: many materials, one precise surface. ADR 0001 accepted. | Is the name final, including the Spanish meaning, the English pronunciation and the trademark risk? | OI-54 | A · 2026-12-14 |
| T1.2 | Namespaces | crates.io `taracea` + `taracea-*`, npm `@taracea/core`, GitHub `taracea`, Pages. Root packument verified. | Is the scoped npm name acceptable long-term, or do you want the unscoped name revisited if npm frees it? | OI-39 (done), OI-34 | A · 2026-12-14 |
| T1.3 | Domains | `taracea.rs` and `taracea.dev` are not bought; Pages works without them. | Buy both when payment is available, one, or neither? | OI-38 | D · 2026-12-14 · trigger: before `0.1.0` announcement |

---

## Part 2 — The three ADRs

**What this part decides.** The three decisions that would be expensive to
reverse after code exists: where geometry lives, how the app is packaged, and
what desktop V1 is.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T2.1 | Shared layout in the host | One taffy engine in the host; metrics from the host; snapping per medium. | Accept the bet that parity is worth a positioned DOM and manual text/IME work? | OI-01 | A · 2026-12-14 |
| T2.2 | App artifact and trust | Wasm component by default; native link for first-party; same data contract. | Are both modes first-class, or is wasm the only supported artifact for V1? | OI-02 | A · 2026-12-14 |
| T2.3 | Desktop V1 | Native shell (`winit` + `wry`) around the web renderer; native GPU later. | Is a WebView acceptable for the first desktop release? | OI-03 | A · 2026-12-14 |

---

## Part 2.5 — Names across the ABI and API

**What this part decides.** Every public name: the WIT package, the world, the
exports, the artifact, the Rust types, the events, the effects, the kinds, the
roles, the props and the crates. A name used in a document is not a decision; the
registry is [naming.md](naming.md).

This pass exists because the first draft used names as if they were settled. They
are not. The `view` conflict — the app method `App::view()` vs the container kind
— is resolved: the kind is `container` (TN.4).

| # | Stop | What it names | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| TN.1 | ABI package | `taracea:app@1` | Is `app` the right package, or should it be `ui`/`runtime`? | OI-55, OI-56 | C · 2026-12-14: package `taracea:app@1` |
| TN.1b | ABI world | `guest` | If the package is `app`, is the world `app`, `guest`, `component` or `ui`? | OI-55, OI-57 | C · 2026-12-14: world `guest` |
| TN.1c | ABI identifier | `taracea:app/guest@1` | Is the component world the canonical identifier, or a manifest string? | OI-55, OI-57 | A · 2026-12-14: component type authoritative |
| TN.2 | Exports | `init`, `dispatch` | Are these the two verbs, or `start`/`handle`? | OI-55 | A · 2026-12-14: `init`/`dispatch` |
| TN.3 | Artifact and files | `app.wasm`, `app/`, `taracea-app.wit` | Do the build artifact and source layout have the right names? | OI-55 | A · 2026-12-14 |
| TN.4 | Core types | `App`, `Context`, `Update`, `Tree`, `Node`, `Props`, `Kind`, `Role`, `Element`; kind `container`, method `view` | Are the types named for what they are, now that the kind/method conflict is fixed? | OI-55, OI-59 | A · 2026-12-14: `container` + `view` |
| TN.5 | Events and effects | `activate`, `change`, `submit`, `key`, `context`, `result`; `call`, `focus`, `scroll_to`, `notify`, `clipboard`, `dialog`, `schedule` | Do the verbs describe the semantic action, not the platform? | OI-55 | C · 2026-12-14: `press` → `activate` |
| TN.6 | Kinds, roles, props | `textbox`, `tablist`, `action`, `label`, `value`, `overflow` | Do kind and role names agree, and is `action` the right word for intent? | OI-55 | C · 2026-12-14: kinds follow roles |
| TN.6b | Gist names | `Thickness`, `AxisAlignment`, `ContentAlignment`; `SpaceEvenly` | Borrow the gist's names, keep Taracea's, or mix? | OI-59 | C · 2026-12-14: adopt all three + `SpaceEvenly` |
| TN.7 | Crates, hosts, CLI | `taracea-core`, `-layout`, `-abi`, `-conformance`, `-host-*`; one CLI package with two binaries | Is `-abi` right for the WIT/bindings, and is `-conformance` the kit? | OI-55 | C · 2026-12-14: `-spec` → `-conformance` |
| TN.8 | Builder methods | `Element::new/role/text/label/grow/padding/gap/child/build` | Is the builder fluent and unambiguous without abbreviations? | OI-55 | A · 2026-12-14 |
| TN.9 | WIT and golden vocabulary | `context`, `event`, `update`; `KeyCode`/`key-code`; JSON names | Do the WIT and JSON names match the Rust names exactly? | OI-55 | C · 2026-12-14: keyboard → `key-code` |

---

## Part 3 — ABI: app ↔ host

**What this part decides.** The exact surface a host can rely on: two calls, two
trust modes and a fatal-error policy. The core stops at the component world; the
manifest, grants, signatures and routing belong to the embedder. If this is wrong,
every host and every app changes.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T3.0 | Core vs platform | UI core: world validation, tree, events, effects, limits. Embedder: identity, grants, signatures, routing. | Is the manifest/describe/grants/signatures part of Taracea or the embedder? | OI-58 | A · 2026-12-14: core minimum; platform V2 |
| T3.1 | Artifact | A component world `taracea:app/guest@1`; `app.wasm` built by the tool. | Is a component the artifact, or do you want a plain wasm module fallback? | OI-44 | A · 2026-12-14 · names → TN.1–TN.3 |
| T3.2 | WIT surface | `init(context)`, `dispatch(context, event)`; typed records; `list<u8>` only for opaque call payloads. | Are two calls enough for the UI contract? | OI-55 | A / C / D |
| T3.3 | Typed WIT vs bytes | Typed `taracea:app/guest@1`; generated bindings; no hand-written codec. | Accept the typed schema, or keep a byte codec? | OI-04 | A · 2026-12-14: typed WIT |
| T3.4 | Lifecycle | Validate component world → instantiate → init → dispatch…; one call at a time. | Is a single app instance per screen enough, or do you need concurrent instances per host? | OI-45 | A · 2026-12-14 |
| T3.5 | Trust modes | Sandboxed wasm and embedded native link; same validation and effect broker. | Does embedded mode need the typed boundary, or is the Rust trait enough if it validates identically? | OI-02 | A / C / D |
| T3.6 | Errors | `err`, trap, fuel, memory and timeout are fatal; effect failures are results. | Is unloading on the first app error too strict, or the right fail-closed policy? | OI-45 | A / C / D |
| T3.7 | Determinism and ownership | No clock, RNG or I/O; no retained host memory; no re-entry. | Is equal-update replay a requirement for V1, or only for the conformance kit? | OI-40 | A · 2026-12-14: replay in tests only |
| T3.8 | Manifest and grants | Removed from the core; embedder owns identity, grants, signatures and routing. | Should any of this return as a V2 platform profile? | OI-11, OI-13 | A · 2026-12-14: outside core; V2 |
| T3.9 | Limits and versions | 4096 nodes, depth 64, 64 KiB strings; major `1` and supported minors. | Are these the right V1 defaults, and is minor negotiation enough? | OI-32 | A · 2026-12-14: keep defaults |
| T3.10 | Native link | Same Rust `App` trait; the host still validates trees, limits and effects. | Accept that native link is a trust-mode change, not a semantics change? | OI-02 | A / C / D |
| T3.11 | Conformance checklist | Lifecycle, determinism, limits, invalid variants, traps, native equivalence. | Is anything missing before this becomes the acceptance suite for every host? | — | A · 2026-12-14: checklist accepted |

---

## Part 4 — Data: context, tree, events, effects

**What this part decides.** The vocabulary. Every host, app, builder and test is
written against these types.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T4.1 | Conventions | Logical units; tree-local `NodeId`; stable `key`; app `action`; UTF-8; ordered children. | Are logical units and a single `f32` box model enough for terminals and retina displays? | — | A / C / D |
| T4.2 | Context | Platform, viewport, scale, theme, host features, color profile, cell metrics, reduced motion. | Is anything missing for a real systems tool (locale, contrast, input mode)? | OI-06, OI-46 | A / C / D |
| T4.3 | Manifest | Removed from the core; the component world is the contract. | Should identity/version/signatures live only in the embedder? | OI-11, OI-49 | A · 2026-12-14: removed |
| T4.4 | Tree structure | Flat, pre-order, one root, ordered children, validated whole. | Is a flat table the right shape, or do you want a recursive builder at the ABI? | — | A / C / D |
| T4.5 | Identity | `key` for host state; `action` for app intent; ids are tree-local. | Accept the two-identity model? It is the cost of stable focus and event intent. | OI-05 | A / C / D |
| T4.6 | Kinds | container, row, column, spacer, text, heading, button, textbox, table, tablist. | Is this the right V1 primitive set, or is a `panel`/`scroll` kind needed first? | — | A / C / D |
| T4.7 | Roles and state | Twelve roles; `checked`, `expanded`, `selected`; heading level 2. | Is the role set enough for tables, tabs and forms, and is fixed level 2 acceptable? | OI-17 | A / C / D |
| T4.8 | Props | Text/value/label/action; grow/shrink/basis; padding/gap; align/justify/wrap; min/max; disabled/focusable/autofocus; overflow. | Is this the full V1 prop set, and is one struct the right schema? | OI-09, OI-10 | A / C / D |
| T4.9 | Events | activate, change, submit, focus, blur, key, pointer, context, result; typed payload. | Does the event set cover real tools (selection, scroll, dialog, command palette)? | OI-07, OI-47 | A / C / D |
| T4.10 | Key chords and pointer | Structured keys with ctrl/alt/shift/meta; enter/leave/move only. | Is hover/move enough for V1, or is drag/selection needed? | OI-47 | A / C / D |
| T4.11 | Effects | call, focus, scroll_to, notify, clipboard, dialog, schedule. | Are these the right requests, with routing outside the app? | OI-12, OI-14 | A / C / D |
| T4.12 | Requests and outcomes | App-assigned `u32` request ids; Ok/Err; typed dialogs; opaque `list<u8>` call payloads. | Is an opaque payload right for operations, or should `call` be typed? | OI-48 | A · 2026-12-14: opaque; embedder owns encoding; reference JSON |
| T4.13 | Host features | hover, pointer, clipboard, dialogs, screen reader. | Is the host-feature list complete for V1, and is "maybe" for TUI clipboard acceptable? | OI-46, OI-51 | A · 2026-12-14: five medium features; Intents out of scope |
| T4.14 | Limits and compatibility | Node/depth/string/effect limits; closed sets; additive minors; no variant reuse. | Are the limits and the minor-version rules strict enough to fail closed without freezing progress? | OI-32 | A · 2026-12-14: limits accepted (T3.9) |

---

## Part 5 — Goldens: the JSON projection

**What this part decides.** Whether the conformance kit and the inspector can
compare the same typed value without a second schema, and whether the example
goldens are unambiguous.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T5.1 | Envelope | `abi`, `kind`, `value`; no frame and no wire version. | Is the envelope enough to identify a golden and reject a mismatch? | OI-53 | A · 2026-12-14 |
| T5.2 | Projection rules | Records, enums, variants, flags, options, bytes, finite floats. | Are the JSON rules unambiguous for independent tools? | — | A · 2026-12-14 |
| T5.3 | Context and event | Field names and variant payloads mirror the WIT schema. | Can a reviewer read a context/event golden without the code? | — | A · 2026-12-14 |
| T5.4 | Update, tree and state | Full records, pre-order nodes, explicit options. | Is a full-value golden better than a sparse/diff golden? | — | A · 2026-12-14 |
| T5.5 | Props and effects | One full props record; effect variants in order. | Is one full record the right trade-off versus optional fields? | OI-10 | A · 2026-12-14 |
| T5.6 | Validation | The host validates the typed value; a golden is test input, not host input. | Does this keep JSON out of the hot path? | — | A · 2026-12-14 |
| T5.7 | Versioning and vectors | The envelope carries the ABI string; the suite owns the vectors. | Do you want a supported-minor range in the envelope, or only the world string? | OI-32 | A · 2026-12-14 |

---

## Part 6 — Layout: shared geometry

**What this part decides.** The boxes. This is the part that makes "one interface,
three media" true or false.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T6.1 | Inputs and viewport | Tree, logical viewport, metrics; no colors, fonts or cells in the engine. | Is a logical viewport plus host metrics enough for TUI, web and desktop? | — | A · 2026-12-14 |
| T6.2 | Metrics | Host shapes grapheme clusters and supplies chrome; engine owns line breaking. | Accept that the host does not break lines and must paint the engine's line boxes? | OI-08 | A · 2026-12-14 |
| T6.3 | Box model | Outer rect = content + padding; no borders or margins; root is the viewport. | Is border-box semantics with no margins enough for dense panels? | — | A · 2026-12-14 |
| T6.4 | Style derivation | Kind defaults plus prop overrides; table is a column of rows; tablist is a row. | Is the kind-to-flex mapping predictable enough, or do you want a stricter table/tablist layout? | — | A · 2026-12-14 |
| T6.5 | Algorithm and text breaking | Build taffy, measure, compute, re-break at final width; UAX #14. | Is engine-owned UAX #14 the right call for CJK, URLs and long identifiers? | OI-23 | A · 2026-12-14 |
| T6.6 | Output | Rect per node; text block with line boxes, byte ranges and baseline; overflow flag. | Does the host get everything it needs to paint without re-measuring? | — | A · 2026-12-14 |
| T6.7 | Snapping | Pixel edges round; terminal floor/ceil; one-cell minimum for interactive targets. | Are these the right snapping rules for crisp pixels and usable TUI targets? | OI-25, OI-26 | A · 2026-12-14 |
| T6.8 | Parity, determinism and performance | Structural parity; epsilon `0.01`; pinned engine versions; 4096 nodes. | Is structural parity plus golden geometry enough, or do you want pixel goldens too? | OI-24 | A · 2026-12-14 |

---

## Part 7 — Host: the interpreter

**What this part decides.** What a host must do to be trusted: widget lifecycle,
input, focus, scrolling, theme, effects and accessibility.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T7.1 | Responsibilities | Host owns geometry, input, focus, scroll, selection, IME, theme, a11y and effects. | Accept that the app cannot query geometry or perform any of these directly? | OI-01 | A · 2026-12-14 |
| T7.2 | Command trace | Nine logical ops; one paint per frame; logical bounds; shared across hosts. | Is the trace the right conformance surface, or do you want a lower-level display list? | — | A · 2026-12-14 |
| T7.3 | Identity and diffing | Keyed identity, positional fallback, remove/create/update/move, state by key. | Is the unkeyed fallback acceptable, or should every focusable node require a key? | OI-05 | A · 2026-12-14: fallback + warning |
| T7.4 | Input normalization | Editing keys consumed; shortcuts as chords; activation; pointer; context. | Does the key table match the tools you want to build (Ctrl+R, Ctrl+K, Esc)? | — | A · 2026-12-14: reserved chords documented |
| T7.5 | Focus | Tab order is pre-order; autofocus first; focus effect; blur/focus events; focus ring. | Is tree-order focus enough, or do you need explicit tab order in V1? | OI-50 | A · 2026-12-14 |
| T7.6 | Scrolling | `overflow`; table defaults to scroll; host offsets; `scroll_to`; overlay scrollbars. | Is host-owned scrolling enough without `visible_range`, wheel and keyboard details? | OI-09, OI-19, OI-20, OI-21 | A · 2026-12-14: host-owned keys in V1 |
| T7.7 | Text editing and IME | App owns value; host owns caret, selection, composition and clipboard. | Is V1 editing (selection + clipboard, no undo/password) enough for a file browser? | OI-15, OI-16, OI-28, OI-29 | A · 2026-12-14: undo is an app chord |
| T7.8 | Theme | Ten semantic tokens; host resolves light/dark/terminal and color depth. | Is the token set enough, and should the app ever influence density or contrast? | OI-52 | A · 2026-12-14 |
| T7.9 | Effects | Immediate effects before paint; async after; broker, timeout, diagnostics. | Is the effect order and failure policy what you want for dialogs and long operations? | OI-12, OI-13 | A · 2026-12-14 |
| T7.10 | Accessibility | Roles, labels, state; ARIA on web/desktop; status line on TUI. | Is role/label/state plus a TUI status line a credible V1 accessibility story? | OI-17, OI-18 | A · 2026-12-14 |
| T7.11 | Host features and degradation | Explicit matrix; unknown kind rejects; no silent fallback. | Are the degradation rules strict enough, and is TUI clipboard "maybe" honest? | OI-51 | A · 2026-12-14 |
| T7.12 | Performance and conformance | 200×60 TUI in one pass; 4096 nodes; keyed diff; host checklist. | Are the budgets realistic for the systems tools you have in mind? | — | A · 2026-12-14: 16 ms full recompute |

---

## Part 8 — Roadmap

**What this part decides.** The order of work and what "done" means for each
phase. The phases are gated by exit criteria, not dates.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T8.1 | Phase 0 — Decide | Design, contracts, ADRs and namespaces accepted. | Is anything besides the P0 register missing before code starts? | — | A · 2026-12-14: exit = no Phase 1 blocker |
| T8.2 | Phase 1 — Contract and headless | WIT, core, ABI, conformance, demo; golden trees and effects; fail closed. | Is the core/platform boundary part of Phase 1, or a later profile? | OI-58 | A · 2026-12-14: core only; platform V2 |
| T8.3 | Phase 2 — Shared layout | Taffy, shaped metrics, pixel/cell snap, golden geometry; dirty subtrees optional. | Is full recompute acceptable for V1, with dirty subtrees later? | OI-08, OI-24 | A · 2026-12-14 |
| T8.4 | Phase 3 — Terminal host | Cell renderer, focus, tables/tablists, color profiles, ANSI snapshots. | Is the file browser the right first proof, and are borders required here? | OI-22 | A · 2026-12-14: no borders in V1 |
| T8.5 | Phase 4 — Web host | DOM mirror, ARIA, IME, Playwright, axe, worker mode. | Is the same artifact on web and TUI the right exit, or is a web-first app needed? | — | A · 2026-12-14 |
| T8.6 | Phase 5 — Desktop host | winit + wry shell, native menus/dialogs/tray/DnD, wasmtime/native link. | Is a WebView shell plus host-side OS integration the right desktop V1? | OI-03, OI-31 | A · 2026-12-14 |
| T8.7 | Phase 6 — Effects and limits | Broker, async results, denial semantics, fuel/epoch/memory limits under fuzzing. | Should effects and limits move earlier, before the web host? | OI-13 | A · 2026-12-14: tree limits P1; broker P3; hardening P6 |
| T8.8 | Phase 7 — Tooling | `cargo taracea`, hot reload, inspector, versioned artifacts. | Is the toolchain in scope for V1, or can it follow the first host? | OI-34 | A · 2026-12-14: `cargo component` in P1; tooling at 0.7.0 |
| T8.9 | Phase 8 — After V1 | Native GPU, virtualization, animation, i18n/bidi, dynamic components, hot reload state. | Is this the right after-V1 list, and is anything missing that would change V1? | OI-21, OI-27, OI-30 | A · 2026-12-14 |
| T8.10 | Status and V1 DoD | One view, one signed artifact, three hosts, navigation and mutation, all suites green. | Is this the right bar for calling V1 done? | — | A · 2026-12-14: versioned, V1 = 0.7.0 |

---

## Part 9 — Risks and pivot triggers

**What this part decides.** Which risks are acceptable and which would force a
design change. The mitigations are already in the contracts; this is the sanity
check.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T9.1 | Platform divergence | One engine, one primitive contract, shared trace and geometry goldens. | Is the trace + goldens enough to keep three hosts from becoming three products? | — | A · 2026-12-14 |
| T9.2 | Web text, selection and IME | Real text elements, hidden input, ARIA; CSS provider only as a fallback. | What real text-editing case would make you switch web to a CSS provider? | OI-08, OI-28 | A · 2026-12-14: multiline editable trigger |
| T9.3 | Desktop is web in a window | Accept for V1; native GPU host when latency or OS integration demands it. | Is the trigger explicit enough to prevent "we will fix it later" drift? | OI-30 | A · 2026-12-14: p95 > 16 ms or >4096 nodes |
| T9.4 | Terminal fidelity | Color profiles, `unicode-width`, golden corpus, documented degradation. | Are CJK/emoji widths and color depth the real TUI risks, or is input the bigger one? | — | A · 2026-12-14: input ambiguity added |
| T9.5 | Wasm overhead | Native link for first-party; wasm for isolation. | Is native link an acceptable escape hatch, or does wasm need a hard latency budget? | OI-02 | A · 2026-12-14: p95 > 16 ms flips default |
| T9.6 | Bus factor and scope | One lead, second registry owner, narrow V1, no registry or editor. | Is a single lead with a second owner realistic for the first year? | OI-35 | A · 2026-12-14 |
| T9.7 | Pivot triggers | CSS provider, native-link default, or drop a primitive that cannot fit cells. | Are these the right three triggers, and is there a fourth you would add? | — | A · 2026-12-14: add no-suite-no-host |

---

## Part 10 — Operations and release

**What this part decides.** How the work is delivered and who owns it. These are
not architecture, but they can block the plan.

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T10.1 | `scaffold` branch | Keep as reference until P0; then adopt, rewrite or discard. | Which path do you want after the review? | OI-37 | A · 2026-12-14: rewrite, reuse taffy/CI |
| T10.2 | Package layout | Facade plus core, layout, abi, conformance; publish in dependency order. | Is this the right shape for the first release? | OI-34 | A · 2026-12-14: abi = WIT bindings |
| T10.3 | CI and conformance | Workspace CI now; conformance matrix and fuzzing in Phase 1. | Is there a CI gate you want before any framework code lands? | OI-40 | A · 2026-12-14: fmt/clippy/test/WIT |
| T10.4 | Governance | Single lead, second owner on every registry, path to co-maintainers. | Do you want a second owner named now, or after the first host? | OI-35 | A · 2026-12-14: before public release |
| T10.5 | First apps | File browser (TUI-first) and service dashboard (web-first). | Are these the right proof apps, or is there a more urgent internal tool? | OI-36 | A · 2026-12-14 |
| T10.6 | Domains and npm | Domains pending payment; scoped npm stays; root packument pending propagation. | Buy the domains now, later, or never? | OI-38, OI-39 | A · 2026-12-14: defer with trigger |
| T10.7 | Releases, security, changelog | `0.1.0` after Phase 1; one minor per phase; audit before a platform. | Is this cadence right, and do you want an ABI changelog from day one? | OI-41, OI-42, OI-43 | A · 2026-12-14: changelog per contract change |

---

## Part 11 — Closing the review

| # | Stop | What the plan says | Question to answer | OI | Decision |
| --- | --- | --- | --- | --- | --- |
| T11.1 | Precedence | Contract > conformance suite > design > code. | Do you accept that the contracts, not the design prose, are normative? | — | A · 2026-12-14 |
| T11.2 | Documentation hygiene | Indexes, relative links, WIT file, open-items register, this tour. | Is anything missing or hard to find? | — | A · 2026-12-14: links and WIT verified |
| T11.3 | Acceptance | Accepting P0 closes Phase 0 and unblocks Phase 1. | Do you want to accept P0 as a block, or stop at each stop? | — | A · 2026-12-14: closed; TN.10 first |

## Original suggested order

The tour closed all three groups on 2026-12-14. The order is kept for future
reopenings:

1. **P0 first.** T2.1–T2.3, TN.1–TN.9, T3.0, T3.3, T4.2, T4.5, T4.8, T4.9,
   T4.11, T6.2 and T7.6 are the decisions that block Phase 1. Accepting them as a
   block is the fastest path; changing one may cascade.
2. **P1 next.** The first host and the V1 definition require T6.7, T7.3–T7.7 and
   T7.10. Deferring them is fine if the trigger is written down.
3. **P2 last.** Packaging, governance, domains, apps and releases can be decided
   while Phase 1 is in progress.

## What happens now

- Phase 0 is closed: the design, the five contracts, ADRs 0001–0005, the naming
  pass and the operations decisions are accepted.
- **TN.10** is closed (Tour 2): the Rust/API names in [naming.md](naming.md) are
  final, and Phase 1 starts with the scaffold rewrite.
- The `scaffold` branch is rewritten against the contracts (OI-37): keep the
  workspace, CI and the taffy layout; drop the byte codec and historical names.
- Phase 1 starts with the WIT world, `taracea-core`, `taracea-abi` bindings and
  `taracea-conformance`; tree limits are enforced there.
- The roadmap puts a minimal broker in Phase 3 and V1 at `0.7.0` (`0.6.0`
  effects/limits, `0.7.0` tooling).
- Every accepted contract change gets a changelog entry with the ABI version and
  a migration note (OI-43).

## Closing summary

- **98 stops** across naming, ABI, data, layout, host, roadmap, risks, operations
  and closing; each has a recorded decision.
- **5 contracts** (`abi`, `data`, `goldens`, `layout`, `host`) and **5 ADRs**
  accepted.
- **ABI:** typed WIT `taracea:app/guest@1`, world `guest`, `init`/`dispatch`;
  concrete package `taracea:app@1.0.0`; no byte codec and no `WIRE_VERSION`.
- **Host:** one shared layout engine, three media, logical command trace, host
  features limited to `hover`, `pointer`, `clipboard`, `dialogs` and
  `screen_reader`.
- **Versions:** `0.1.0` core, `0.2.0` layout, `0.3.0` TUI, `0.4.0` web, `0.5.0`
  desktop, `0.6.0` effects/limits, `0.7.0` tooling = V1.
- **Remaining items** are deferred with triggers or scheduled: TN.10 names,
  IME/paste/`Context` 1.1/event extensions, TUI clipboard, domains, trademark and
  derived name reservations. None blocks Phase 1.
