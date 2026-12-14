# Open items register

Everything that is not closed yet, with an owner-facing decision. The [review
tour](review.md) walks the whole plan in order; this register is the
authoritative list behind it.

**Status:** 2026-12-14 · target: `taracea:app/guest@1`

## How to read this

| Status | Meaning |
| --- | --- |
| `proposed` | An ADR or contract contains a recommendation; it needs accept/change. |
| `accepted` | The decision is normative; the ADR or contract is updated. |
| `rejected` | The proposal is not adopted; the contract is updated to exclude it. |
| `open` | No recommendation yet, or the recommendation is not written down. |
| `deferred` | Deliberately after V1, with a trigger and a phase. |
| `done` | Closed; evidence is linked. |

| Priority | Meaning |
| --- | --- |
| `P0` | Gates Phase 1. Do not write framework code until these are accepted or explicitly deferred. |
| `P1` | Gates the first real host or the V1 definition of done. |
| `P2` | Product, operations, governance or after-V1 work. |

An item closes in one of three ways:

- **accept** — the proposal becomes normative; update the ADR/contract and add a
  conformance test;
- **change** — rewrite the proposal, re-review, then accept;
- **defer** — record the phase and the trigger that reopens it.

Silence is not acceptance. A changed decision that is not recorded is drift.

## Summary

### P0 — gates Phase 1

| ID | Area | Question | Current proposal | Status |
| --- | --- | --- | --- | --- |
| OI-01 | ADR 0002 | Does the host own all geometry? | Yes: taffy in the host, host metrics, host snap. | accepted 2026-12-14 |
| OI-02 | ADR 0003 | Wasm only, or wasm plus native link? | Both, same contract; wasm for sandboxing, native link for first-party. | accepted 2026-12-14 |
| OI-03 | ADR 0004 | Desktop V1: native renderer or webview shell? | `winit` + `wry` shell around the web renderer; native GPU later. | accepted 2026-12-14 |
| OI-04 | ABI | Is the live boundary typed WIT or versioned bytes? | Typed `taracea:app/guest@1`; `list<u8>` only for opaque call payloads. | accepted 2026-12-14 |
| OI-05 | Data | Positional ids, keys, or action ids? | `key` for identity, `action` for intent; ids stay tree-local. | accepted 2026-12-14 |
| OI-06 | Data | When does the app see context? | On every call; a `context` event replaces `resize`. | accepted 2026-12-14 |
| OI-07 | Data | Opaque string payloads or typed payloads? | Typed: text, key chord, pointer, result. | accepted 2026-12-14 |
| OI-08 | Layout | Who breaks text lines? | Host shapes clusters; engine breaks and returns line boxes. | accepted 2026-12-14 |
| OI-09 | Data/Host | How do tables scroll? | `overflow` prop; `Table` defaults to scroll; host owns offsets. | accepted 2026-12-14 |
| OI-10 | Data/WIT | One props struct or a schema per kind? | One WIT record; no presence mask; unknown field names are a schema error. | accepted 2026-12-14 |
| OI-11 | ABI | Does the app declare capabilities and operations? | No manifest in the UI core; embedder owns grants; V2 platform profile. | rejected for core · V2 |
| OI-12 | Data | Can the app focus or scroll itself? | Host-owned; `focus` and `scroll_to` effects. | accepted 2026-12-14 |
| OI-55 | Naming | Are the ABI and public API names final? | All names accepted 2026-12-14 in TN.10; the registry is closed. | accepted 2026-12-14 |
| OI-58 | Scope | Is the manifest/describe/grants/signatures part of the UI core or the embedder? | Keep the UI core minimal; the embedder owns identity, grants, signatures and routing. | accepted 2026-12-14 |

### P1 — first host and V1

| ID | Area | Question | Current proposal | Status |
| --- | --- | --- | --- | --- |
| OI-13 | Effects | How does an app learn which operations were granted? | V2 platform profile; in V1 a denial is a `Denied` result. | deferred |
| OI-14 | Effects | Does `navigate` stay in the app ABI? | No; routing is embedder-owned. | rejected |
| OI-15 | Text | Who owns undo/redo? | App-owned; no undo in V1; host-local undo rejected; host delivers the chord. | accepted 2026-12-14 |
| OI-16 | Text | How much editing is in V1? | Selection and clipboard in V1; password and max-length later. | accepted 2026-12-14 |
| OI-17 | A11y | Heading levels and richer state? | Heading level 2 fixed in V1; add `level` in 1.1. | deferred |
| OI-18 | A11y/Table | Column model or flex rows? | Explicit roles and flex rows; no column model in V1. | accepted 2026-12-14 |
| OI-19 | Host | Keyboard scrolling: host or app? | Host consumes unmodified PageUp/PageDown/Home/End in a scroll container; modifiers are `key`. | accepted 2026-12-14 |
| OI-20 | Host | Scrollbar: overlay or reserved space? | Overlay in V1. | accepted 2026-12-14 |
| OI-21 | Host | Virtualization and `visible_range`? | Defer to V1.1. | deferred |
| OI-22 | Layout | Border/panel primitive? | Defer; needs a host-supplied border metric. | deferred |
| OI-23 | Layout | Text alignment and tab stops? | Defer. | deferred |
| OI-24 | Layout | Cross-architecture float determinism? | Compare with `0.01` logical-unit epsilon. | accepted 2026-12-14 |
| OI-25 | Layout | Terminal baseline? | Host profile; default near 80% of cell height. | accepted 2026-12-14 |
| OI-26 | Layout | Fractional scale and browser zoom? | Round snapped edges; keep logical layout exact. | accepted 2026-12-14 |
| OI-27 | Layout | Bidi and complex scripts? | Phase 8. | deferred |
| OI-28 | Text | IME edge cases? | Phase 4/5; no composition events. | deferred 2026-12-14 |
| OI-29 | Security | Paste limits and clipboard sandboxing? | Plain text, 1 MiB cap; no HTML; the host rejects oversize with a diagnostic. | accepted 2026-12-14 |
| OI-30 | Desktop | Native GPU host trigger? | Latency, GPU-heavy views or missing OS integration; new ADR. | deferred |
| OI-31 | Desktop | Native menu/tray/DnD/deep-link events? | Host-side in V1; event schema later. | deferred |
| OI-32 | ABI | Exact minor or range? | Host accepts major `1` and the minors it supports. | accepted 2026-12-14 |
| OI-33 | ABI | Manifest caching and re-describe? | No manifest in the core; V2 platform profile only. | deferred |
| OI-44 | ABI | Component only, or a plain wasm module fallback? | Component only in V1; `jco` for web; a plain module is a separate profile. | accepted 2026-12-14 |
| OI-45 | ABI/Host | One instance per screen, and what on a fatal error? | One instance per screen; a host may run several; fatal error unloads, no auto-restart. | accepted 2026-12-14 |
| OI-46 | Data | Is `Context` complete (locale, contrast, input mode, host features)? | Keep the current fields; add locale/contrast/input mode in 1.1. | deferred 2026-12-14 |
| OI-47 | Data | Is the event set complete (selection, scroll, command palette, drag)? | Keep the current set; selection/scroll/drag are later. | deferred 2026-12-14 |
| OI-48 | Effects | Opaque call params or a typed operation schema? | Opaque bytes; the embedder owns the operation schema and encoding. Reference V1 convention: UTF-8 JSON. | accepted 2026-12-14 |
| OI-50 | Host | Tab order overrides beyond tree order? | Tree order only in V1; explicit tab order in 1.1. | deferred |
| OI-51 | Host | Does TUI claim clipboard? | Only when OSC 52 is verified; otherwise false. | deferred 2026-12-14 · Phase 3 |
| OI-57 | Release | Migrate the published `0.0.1` ABI string to `taracea:app/guest@1`? | Fold into `0.1.0`; `0.0.1` stays historical. | accepted 2026-12-14 |
| OI-60 | ABI | Does the produced component preserve the `guest` world name? | Host validates the imported `taracea:app/types@1.0.0` interface and exports; `guest` is a tooling/ABI-family label. | accepted 2026-12-14 |
| OI-61 | Scope | Is a remote-UI service (the Anthracite model) part of Taracea's runtime? | No: the app runs on the host. A remote projection is an embedder layer built on a host. | accepted 2026-12-14 |
| OI-59 | Naming | Adopt gist names: `Thickness`, `AxisAlignment`/`ContentAlignment`, `SpaceEvenly`? | Adopted 2026-12-14, including `SpaceEvenly`. | accepted |

### P2 — product, operations, governance

| ID | Area | Question | Current proposal | Status |
| --- | --- | --- | --- | --- |
| OI-34 | Packaging | One crate or facade plus components? | Facade plus `core`, `layout`, `abi`, `conformance`; CLI `taracea-cli`; hosts `taracea-host-*`; `abi` is generated WIT bindings, not a codec. | accepted 2026-12-14 |
| OI-35 | Governance | Single lead or group from day one? | Single lead; two owners on every registry; second owner before the first public release. | accepted 2026-12-14 |
| OI-36 | Product | Which apps prove V1? | A file browser (TUI-first) and a service dashboard (web-first). | accepted 2026-12-14 |
| OI-37 | Delivery | Adopt, rewrite or discard `scaffold`? | Rewrite against the contracts; reuse workspace, CI and the taffy layout; drop the byte codec and historical names. | accepted 2026-12-14 |
| OI-38 | Namespace | Buy `taracea.rs` and `taracea.dev`? | Deferred 2026-12-14; trigger: before announcing `0.1.0` or the first public app. | deferred |
| OI-39 | Namespace | npm root packument? | Verified 2026-12-14: packument, `/latest` and `npm view` return `0.0.1`; scoped name stays. | done |
| OI-40 | CI | Conformance matrix and fuzzing? | Gate `fmt`, `clippy`, `test` and WIT validation now; conformance and fuzz in Phase 1. | accepted 2026-12-14 |
| OI-41 | Release | Cadence and versioning after `0.0.1`? | `0.1.0` after Phase 1; one minor per phase; `0.7.0` is V1; no breaking within a major. | accepted 2026-12-14 |
| OI-42 | Security | Audit cadence? | Revisit at each phase exit; external audit before a platform launch. | accepted 2026-12-14 |
| OI-43 | Docs | ABI changelog and migration notes? | One changelog per accepted contract change. | accepted 2026-12-14 |
| OI-49 | ABI | Manifest integrity and signatures? | V2 platform profile; the UI core has no manifest. | deferred |
| OI-52 | Theme | Can the app influence density, contrast or colors? | No; host tokens only. Revisit for high-contrast if needed. | deferred |
| OI-53 | Goldens | Envelope magic/checksum for stored files? | No magic; the golden envelope carries the ABI string. | rejected |
| OI-54 | Legal | Trademark search for Taracea in software classes 9/42? | Confirm before a commercial launch; existing marks are furniture/marketing. | deferred 2026-12-14 |
| OI-56 | Namespace | Reserve derived names `taracea-app` / `taracea-runtime`? | Do not reserve; only ship the names in the package layout and accept squatting risk. | accepted 2026-12-14 |

## P0 in detail

### OI-01 — Shared layout in the host

**Question.** Does one engine compute all geometry, or does each host use its
native layout?

**Proposal.** `taracea-layout` over taffy runs in the host, with host metrics and
host snapping. The app never measures or queries geometry. See
[ADR 0002](../adr/0002-shared-layout.md).

**Alternative.** CSS for web, Yoga or a terminal grid for TUI, a native toolkit
for desktop. It is cheaper per host and guarantees drift.

**If changed.** The parity suite, DOM mirror, focus preservation and the V1
promise all change. This is the load-bearing bet; a reversal is a new ADR, not an
edit.

**Close by.** Accept ADR 0002.

### OI-02 — App artifact and trust modes

**Question.** Is the app always wasm, or is native link a first-class mode?

**Proposal.** Both, behind the same data contract. Sandboxed wasm for platforms
and third parties; native link for first-party product builds. See
[ADR 0003](../adr/0003-app-artifact.md).

**Alternative.** Wasm only (permanent sandbox tax on desktop) or native only (no
browser, no platform isolation). Two contracts is the worst option.

**If changed.** The ABI, the host runtime and the tooling shrink or grow; the
security story changes most.

**Close by.** Accept ADR 0003.

### OI-03 — Desktop V1

**Question.** Is the first desktop host a native renderer or a native shell
around the web renderer?

**Proposal.** `winit` + `wry` window with the same DOM renderer; native menus,
dialogs, tray, DnD and deep links in the shell. A native GPU host is later. See
[ADR 0004](../adr/0004-desktop-v1.md).

**Alternative.** Native renderer first (months of text/IME/a11y before a desktop
release) or native toolkit wrappers (three widget sets, three behaviors).

**If changed.** The desktop schedule and the web host's scope change together.

**Close by.** Accept ADR 0004.

### OI-04 — Typed WIT or bytes (decided: typed WIT)

**Question.** Is the live ABI a typed WIT world or a versioned byte frame behind a
minimal WIT shim?

**Decision (2026-12-14).** Typed WIT. The world is `taracea:app/guest@1`;
`context`, `tree`, `event`, `effect` and `update` are records, variants and
flags. `wit-bindgen`/`jco` generate the bindings. `list<u8>` remains only in
`call-request.params` and `outcome.ok`, where the payload is intentionally
opaque.

**Why.** The component model already provides the schema, the canonical ABI and
generated bindings. A hand-written codec adds a second schema, a decoder to fuzz
and a wire version to keep in sync. Native link can use the same generated Rust
types.

**Cost.** The host validates the typed value and enforces limits after decoding;
it no longer inspects a compact frame first. That is the same semantic work,
minus the second schema. The [goldens](goldens.md) remain JSON for tests and the
inspector.

**Close by.** Accepted; recorded in [ADR 0005](../adr/0005-typed-wit.md).

### OI-05 — Identity and intent

**Question.** How does the host preserve focus/scroll across updates, and how does
the app know which button was pressed?

**Proposal.** `Node.key` is a stable identity; `Props.action` is the app intent;
`NodeId` is tree-local. Events echo node, key and action. See
[data.md](data.md#identity).

**Alternative.** Stable app-assigned node ids (more app bookkeeping, still no
intent) or positional diffing (focus breaks when a row is inserted).

**If changed.** The builder, event matching and every host diff change. This is
the most expensive P0 detail to reverse after code exists.

**Close by.** Accept the identity sections of [data.md](data.md) and update the
scaffold builder.

### OI-06 — Context on every call

**Question.** How does the app see viewport, theme, scale and host features?

**Proposal.** `init(context)` and `dispatch(context, event)`; a `context` event is
emitted when any field changes. `resize` is not a separate event. See
[data.md](data.md#context).

**Alternative.** Context only at init plus a `resize` event; the app caches and
patches it.

**If changed.** The ABI signatures and every app's update function change.

**Close by.** Accept [data.md](data.md#context) and [data.md](data.md#events).

### OI-07 — Typed payloads

**Question.** Does an event carry one string or a typed payload?

**Proposal.** Typed: text, key chord, pointer or result. WIT spells each variant;
the app does not parse a string. See [data.md](data.md#events).

**Alternative.** A string payload with app-level parsing, or one CBOR blob per
event. Flexible, but every app re-implements parsing and version checks.

**If changed.** Event constructors, WIT variant cases and every app's match arms
change.

**Close by.** Accept [data.md](data.md#events) and the WIT variant.

### OI-08 — Text metrics and line boxes

**Question.** Who breaks text lines, and what does the engine return?

**Proposal.** The host shapes grapheme clusters and supplies chrome; the engine
owns UAX #14 line breaking and returns `TextLine` boxes. The host paints those
ranges and never re-breaks. See [layout.md](layout.md#metrics) and
[layout.md](layout.md#text-breaking).

**Alternative.** The host breaks text and returns a height. It is simpler per
host and drifts immediately between proportional and monospace fonts.

**If changed.** The layout trait, every host's text path and the parity suite
change.

**Close by.** Accept [layout.md](layout.md#metrics).

### OI-09 — Overflow and table scrolling

**Question.** How does a table with more rows than space scroll?

**Proposal.** `overflow = visible | clip | scroll` on containers; `Table` defaults
to `scroll`; the host owns offsets and `scroll_to`; the engine never clips. See
[data.md](data.md#props) and [host.md](host.md#scrolling).

**Alternative.** Always clip (unusable tables), a separate scroll kind (more
primitives), or app-managed offsets (the app would need geometry it cannot see).

**If changed.** Props, WIT fields, host state and keyboard scrolling change.

**Close by.** Accept `overflow` in [data.md](data.md#props) and the WIT record.

### OI-10 — Props schema

**Question.** One typed props struct for all kinds, or a schema per kind?

**Proposal.** One WIT record for V1; every field is present and typed. Split per
kind only when a kind needs exclusive fields. See [data.md](data.md#props).

**Alternative.** Per-kind enums (precise, more code) or a smaller record with
optional fields.

**If changed.** The Rust types, the WIT record and every builder change.

**Close by.** Accept [data.md](data.md#props).

### OI-11 — Manifest and grants (rejected in the UI core)

**Question.** Does an app declare what it needs, and does the host grant it?

**Decision (T3.0).** No. `describe`, the manifest, operation grants and signatures
are not part of `taracea:app/guest@1`. The embedder owns identity,
installation, authorization and signatures. A V2 platform profile may define a
manifest and an authority model, but it is a separate layer.

**Why.** The component world already identifies the contract; a manifest `abi`
string duplicates it. Grants and signatures are policy, not UI semantics.

**Alternative.** Keep the manifest in the core for diagnostics and least
privilege; accept a second source of truth and a larger ABI.

**Close by.** Reopen only with a V2 platform ADR.

### OI-12 — Focus and scroll effects

**Question.** Can the app focus a node or scroll it into view?

**Proposal.** Host owns both; the app requests `focus { node }` and
`scroll_to { node, align }`. No result. Routing is not an app effect; see OI-14.
See [data.md](data.md#effects).

**Alternative.** App-managed focus (diverges per platform) or no scroll request
(the app cannot reveal an error field).

**If changed.** Focus preservation, form validation and the host effect queue
change.

**Close by.** Accept [data.md](data.md#effects).

### OI-55 — Naming pass

**Question.** Are the names in the ABI, the Rust API, the WIT and the crates
final, or are we still assuming them?

**Proposal.** Treat every public name as a decision. [naming.md](naming.md) is the
registry; the tour reviewed it in TN.1–TN.9, and TN.10 closed the Rust/API rows on
2026-12-14. The component form is accepted (T3.1), the package is
`taracea:app@1` and the world is `guest` (TN.1/TN.1b). The ABI family is
`taracea:app/guest@1`; `describe` and the manifest are removed by T3.0.
`init`/`dispatch`, `app.wasm`, `container`, `activate`, the kind/role/event/effect
sets, the core types and the crate/host/CLI names are final.

**Why it matters.** Names that cross the ABI are expensive to rename; names that
only exist in Rust are cheaper. The `view`/`container` conflict is resolved and
the registry is closed before code starts.

**Close by.** Closed 2026-12-14. A rename is now an ABI or release decision.

### OI-58 — Core vs platform boundary

**Question.** Are `describe`, the manifest, operation grants and signed
bundles part of the UI contract, or the embedder's platform?

**Proposal.** The core is UI-only: validate the component world, carry the tree,
events, effects, context and limits. The embedder owns app identity, version
display, installation, grants, signatures and routing. If a manifest is useful,
it is a separate optional platform profile, not part of
`taracea:app/guest@1`.

**Why.** The component model already identifies the implemented world; an `abi`
string in the manifest duplicates it. Grants and signatures are policy, not UI
semantics. Copying a platform manifest into the UI core turns Taracea into an app
platform by accident.

**Alternative.** Keep the manifest in the core for convenience and diagnostics;
accept two sources of truth and a larger surface.

**If changed.** If the manifest stays, `describe`, `abi` and `Manifest` remain,
and every host must verify both the component type and the manifest.

**Close by.** Accepted T3.0 · 2026-12-14.

### OI-60 — World name in the produced component

**Question.** Does the component artifact preserve the `taracea:app/guest@1`
world name that the host is supposed to validate?

**Finding.** The Phase 1 demo builds with `wit-bindgen` and
`wasm-tools component new`. The produced component type is `root:component`; it
imports `taracea:app/types@1.0.0` and exports `init`/`dispatch`. The `guest`
world name is present in the custom section
(`component-type:...:taracea:app@1.0.0:guest`) but not in the component type
exposed by `wasm-tools component wit`.

**Options.** (a) The host validates the imported `taracea:app/types@1.0.0`
interface and the exported signatures; the world name remains a tooling label.
(b) Export the `types` interface from the world so the component type carries a
named interface. (c) Change the WIT layout so the world name is preserved, if the
toolchain supports it.

**Recommendation.** (a) for V1: validate the concrete interface package, major and
exported signatures; keep `taracea:app/guest@1` as the ABI family in docs and
goldens. **Accepted 2026-12-14.**

### OI-61 — Placement: the app runs on the host

**Question.** Does the core serve a remote-UI model, where a service exposes an
interface and thin clients render it?

**Proposal.** No. Taracea is local: the host owns the app instance, the layout and
the rendering for one medium. There is no remote app mode, no attach/detach, no
session multiplexing and no transport in the core. The Anthracite model can be
built on Taracea as an embedder layer: a server runs the host and its own protocol
projects the tree and the command trace to thin clients. Taracea permits that
because the tree is data and the trace is deterministic, but does not force it;
`Context`, events, effects and the ABI assume no peer.

**Why.** A remote UI brings identity, sessions, reconnect, flow control and trust
per client — platform concerns the scope already assigns to the embedder. Baking
them into the core would make every local host pay for a model it does not use.

**Boundary.** The golden JSON is a test convention, not a remote protocol, and a
host feature is a property of the medium, not a grant to a connection.

**Close by.** Accepted 2026-12-14; recorded in [scope.md](../design/scope.md#placement).

## P1 notes

- **OI-13 — Grant discovery (V2).** In V1 a denial is a `Denied` result; there is
  no manifest. Grant introspection belongs to the V2 platform profile if it is
  ever specified.
- **OI-14 — `navigate` (rejected).** Routing is embedder-owned and is not an app
  effect. The embedder may dispose and reinitialize the app; the UI core does not
  know about routes.
- **OI-15 — Undo/redo.** The app owns the value, so a host-local undo stack would
  diverge. The host delivers `Ctrl+Z`/`Ctrl+Shift+Z` as `key`; an app that wants
  undo models a history over the values it receives.
- **OI-16 — Text editing scope.** V1: caret, selection, copy/cut/paste, IME
  commit. Not V1: password fields, max length, rich text, drop.
- **OI-17 — Heading levels.** V1 maps `heading` to level 2. Add `level: 1..=6` in
  1.1; it is additive, but it changes the a11y goldens.
- **OI-18 — Table semantics.** V1 is a column of flex rows with explicit
  `row`/`columnheader`/`rowheader`/`cell` roles. No column widths, sorting or
  header inference. A real grid is a later primitive.
- **OI-19 — Keyboard scrolling.** The host consumes unmodified PageUp/PageDown/
  Home/End when focus is inside a scroll container and outside a text input;
  with a modifier they are app key events. The app still uses `scroll_to` for a
  specific reveal.
- **OI-20 — Scrollbar.** Overlay in V1; it does not consume cells or logical
  space. Reserved gutters would change geometry, so they need a contract change.
- **OI-21 — Virtualization.** Deferred to V1.1 with `visible_range`; V1 renders the
  whole table under the node limit.
- **OI-22 — Borders.** Deferred. A border needs a host-supplied border metric
  before it can share geometry; otherwise pixels and cells diverge.
- **OI-23 — Text alignment.** Deferred; V1 is left-aligned. Tab stops are also
  later.
- **OI-24 — Float epsilon.** `0.01` logical units is the proposal. Validate on
  x86_64, aarch64 and wasm before freezing the golden suite.
- **OI-25 — Terminal baseline.** Proposal: host profile, default 0.8 × cell
  height. It affects text line boxes, so it must be in the profile.
- **OI-26 — Fractional scale.** Snap physical edges with `round`; keep logical
  layout exact. Browser zoom must re-layout, not scale a cached bitmap.
- **OI-27 — Bidi.** Deferred to Phase 8. V1 is LTR and must say so, not misorder
  text silently.
- **OI-28 — IME.** Web/desktop use hidden inputs; TUI sees committed characters.
  Linux terminals and web workers are the risky cases; test them in Phase 4/5.
- **OI-29 — Paste.** Plain text only, 1 MiB cap, no HTML. The host rejects an
  oversize payload with a diagnostic; it never truncates silently.
- **OI-30 — Native GPU host.** Trigger: unacceptable input latency, GPU-heavy
  views or OS integration a WebView cannot provide. New ADR, same layout.
- **OI-31 — Native shell events.** V1 keeps menus, tray, DnD and deep links
  host-side; an app event schema is later.
- **OI-32 — ABI versions.** Accept major `1` and the minors the host supports;
  the component world is the only version to negotiate.
- **OI-33 — Manifest caching.** There is no manifest in the UI core. If a V2
  platform profile adds one, cache it by artifact hash and keep `describe`
  idempotent.
- **OI-44 — Artifact form.** V1 is component-only; the host hides whether `jco`
  or wasmtime is used. A plain module would be a second profile, not a fallback.
- **OI-45 — Instances and fatal errors.** One app instance per screen; a host may
  run several, serialized. A fatal error unloads the instance; V1 does not
  auto-restart or restore state.
- **OI-46 — Context completeness.** Locale, contrast and input mode are real
  needs; add them as additive context fields in 1.1. V1 has `reduced_motion` and
  `color`.
- **OI-47 — Event completeness.** The V1 set is activation, edit, focus, key,
  pointer, context and result. Selection ranges, scroll offsets, drag and command
  palette are later; apps compose them from keys and effects.
- **OI-48 — Operation payloads.** Opaque bytes keep the framework out of
  operation schemas and encodings. The reference V1 convention is UTF-8 JSON,
  but the broker owns the choice; a typed schema belongs to the embedder, not the
  core ABI.
- **OI-50 — Tab order.** Tree order only in V1. An explicit `tab_index` prop and
  host state are additive in 1.1.
- **OI-51 — TUI clipboard.** Claim it only when OSC 52 is verified in the target
  terminal; otherwise `false` and the app falls back.
- **OI-59 — Designer gist names.** The gist's `Box` is a rectangle, so it is not
  a candidate for the container kind. `Thickness`, `AxisAlignment`,
  `ContentAlignment` and `SpaceEvenly` were adopted on 2026-12-14 (TN.6b). See
  [the reference](../reference/designer-gist.md).
- **OI-57 — ABI migration.** `taracea 0.0.1` and `@taracea/core 0.0.1` expose
  `taracea:ui@1`. The migration folds into `0.1.0`: the new component world is
  `taracea:app/guest@1`, constants in Rust and npm change, and `0.0.1` stays in
  registry history. Do not reuse the old string.

## P2 notes

- **OI-34 — Packaging.** Facade `taracea` plus `taracea-core`, `taracea-layout`,
  `taracea-abi` and `taracea-conformance`; CLI package `taracea-cli`; hosts
  `taracea-host-{tui,web,desktop,headless}`. `taracea-abi` holds generated WIT
  bindings and conversions; the byte codec is dropped.
- **OI-35 — Governance.** Single lead for now, a second owner on crates.io, npm
  and GitHub before the first public release, and a written path to co-maintainers
  (OI-35).
- **OI-36 — First apps.** A file browser (TUI-first) and a service dashboard
  (web-first) exercise tables, navigation, effects and focus. They are also the
  demo artifacts for the conformance kit.
- **OI-37 — Scaffold.** Rewrite against the contracts: keep the workspace, CI and
  the taffy layout, replace core and ABI, and drop the byte codec and historical
  names (`View`, `TextInput`, `Tabs`, `Press`, `taracea:ui@1`).
- **OI-38 — Domains.** Deferred 2026-12-14. Trigger: before announcing `0.1.0` or
  the first public app. `.rs` is canonical and `.dev` redirects; Pages works on
  `taracea.github.io` until then, and adding a CNAME is cheap.
- **OI-39 — npm root.** Verified 2026-12-14: the packument, `/latest` and
  `npm view @taracea/core` all return `0.0.1`. Propagation is done; the scoped
  name is final.
- **OI-40 — CI.** Every PR gates `fmt --check`, `clippy -D warnings`, `test` and
  `wasm-tools component wit`. Phase 1 adds the conformance matrix, replay
  equality and validator fuzzing; no host is trusted before that.
- **OI-41 — Releases.** `0.1.0` after Phase 1; one minor per phase; `0.7.0` is
  V1; no breaking changes inside a major. The ABI major and the crate version are
  separate.
- **OI-42 — Security.** Revisit at every phase exit; an external audit belongs
  before a platform that hosts third-party apps.
- **OI-43 — Changelog.** Every accepted contract change gets an entry with the
  ABI version and a migration note.
- **OI-49 — Manifest integrity.** There is no manifest in the UI core. Signed
  artifacts, hashes and bundle verification belong to the V2 platform profile;
  V1 trusts the artifact source.
- **OI-52 — Theme influence.** The app names semantics; the host owns density,
  contrast and colors. A high-contrast theme is a host token, not an app prop.
- **OI-53 — Golden envelope.** There is no frame. A golden carries
  `"abi": "taracea:app/guest@1"`; a checksum is a tooling concern, not part
  of the contract.
- **OI-54 — Trademark.** Existing *Taracea* marks are furniture (class 20) and
  marketing (class 35); software is classes 9 and 42. Low risk, but confirm with a
  search before a commercial launch or a paid support offering.
- **OI-56 — Derived name reservations.** `taracea-ui`, `taracea-app` and
  `taracea-runtime` are free on crates.io, npm and PyPI (2026-12-14); bare `app`
  and `runtime` are taken. Decision: do not reserve derived names; ship only the
  names in the package layout and accept the squatting risk.

## Done

| Item | Evidence |
| --- | --- |
| Name **Taracea** | [ADR 0001](../adr/0001-naming.md) |
| crates.io `taracea 0.0.1` | <https://crates.io/crates/taracea> · docs.rs green |
| npm `@taracea/core 0.0.1` | <https://www.npmjs.com/package/@taracea/core> · root packument verified 2026-12-14 |
| GitHub org and repo | <https://github.com/taracea/taracea> |
| CI, release `v0.0.1`, Dependabot, secret scanning | repository settings |
| GitHub Pages | <https://taracea.github.io/> |
| Design of record | [docs/design](../design/README.md) |
| Normative contracts (draft) | [docs/contracts](README.md) |
| Session in `/projects/taracea`, `main` clean | git |

## Review cadence

- P0 before any Phase 1 code.
- P1 before the first host ships.
- P2 before a public release.
- Every phase exit re-reads this register; a deferred item either stays deferred
  with a trigger or becomes P0 for the next phase.
