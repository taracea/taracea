# Contracts

Normative interfaces between the pieces of Taracea. The [design](../design/README.md)
explains why; these documents state what must be true.

**Status:** accepted · 2026-12-14 · target: `taracea:app/guest@1`

Scope is fixed in [the design's scope page](../design/scope.md): the UI core is
not an app platform, and Intents, grants, operation schemas and payload encodings
belong to the embedder.

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are used as in RFC 2119.
A MUST without a conformance test is a TODO, not a contract.

## The pieces

```text
              ┌────────────────────────────────┐
              │ app (Rust → wasm component)    │
              │ state · view · update          │
              └───────────────┬────────────────┘
                              │ abi.md · data.md · taracea-app.wit
                              │ context, event → tree, effects
              ┌───────────────▼────────────────┐
              │ host (trusted interpreter)     │
              │ diff · input · focus · theme   │
              └───────┬────────────────┬───────┘
                      │ layout.md      │ host.md
              ┌───────▼────────┐  ┌────▼─────────────────┐
              │ layout engine  │  │ platform backend     │
              │ taffy + text   │  │ cells / DOM / GPU    │
              └────────────────┘  └──────────────────────┘
```

| Contract | Parties | Settles |
| --- | --- | --- |
| [abi.md](abi.md) | app ↔ host | artifact, lifecycle, WIT surface, errors, trust modes, version negotiation |
| [data.md](data.md) | app ↔ host | context, tree, identity, kinds, roles, props, events, effects, host features, limits |
| [goldens.md](goldens.md) | tests ↔ inspector | JSON projection, canonical rules, validation |
| [layout.md](layout.md) | host ↔ layout engine | text metrics, style derivation, geometry, line boxes, snapping |
| [host.md](host.md) | host ↔ platform | command trace, diffing, input, focus, scroll, effects, accessibility |

The executable form of the WIT surface lives in [`taracea-app.wit`](taracea-app.wit).

## Invariants

These hold across every contract:

1. **The app is data.** It has state, `view` and `update`. It never draws, never
   measures text, never reads a clock or a file, and never calls the host.
2. **The host is the interpreter.** It owns geometry, input normalization, focus,
   scrolling, selection, IME, theme resolution, accessibility and effect
   execution.
3. **Everything is bounded.** Trees, strings, effects and runtime resources have
   limits. Unknown kinds, roles or schema versions fail closed; no partial tree
   is ever rendered.
4. **Drift is a test failure.** The same scripted app, tree and input MUST produce
   the same logical command trace on every host. Hosts differ in resolution, not
   in structure.
5. **The major is immutable.** `taracea:app/guest@1` does not change.
   Additive changes ship as a new minor; breaking changes are a new major.

## Precedence

When documents disagree, this order wins:

1. the contract in this directory;
2. the executable conformance suite;
3. the design documents;
4. code and comments.

The Rust types in `taracea-core` MUST match [data.md](data.md) and the WIT
interface in [`taracea-app.wit`](taracea-app.wit). If they do not, the code is
wrong.

## Resolved refinements

The first design summary left several details open. This set of contracts resolves
them as follows; each item was accepted in the review tour.

1. **Core minimum.** The UI core has `init` and `dispatch`, no `describe`, no
   manifest and no grants. The component world is the contract; identity,
   installation, grants, signatures and routing belong to the embedder. Platform
   authority is a V2 profile, outside `taracea:app/guest@1`.
2. **Context on every call.** `init` and `dispatch` both receive the current
   `Context`. A single `context` event replaces the standalone `resize` event;
   the app reads viewport, scale, theme and host features from the argument.
3. **Node keys and action ids.** `Node.key` is a stable identity for host state
   (focus, scroll, selection); `Props.action` is the app-defined intent echoed
   by `activate`, `change` and `submit`. Frame-local `NodeId`s are for geometry and
   diagnostics, not identity.
4. **Typed event payloads.** Events carry a typed payload (text, key chord,
   pointer, result) instead of one opaque string.
5. **`focus` and `scroll_to` effects.** The app can request focus and scrolling
   but cannot perform either. Routing is embedder-owned and is not an app effect
   in the UI core.
6. **Richer layout props.** `shrink`, `basis`, four-sided `padding`, `align`,
   `justify`, `wrap` and `max_*` join the original `grow`, `padding`, `gap` and
   minimums. Margins and borders stay out of V1.
7. **Shaped-text metrics.** The host supplies grapheme-cluster advances and
   chrome metrics; the engine owns line breaking and returns line boxes, so
   hosts do not re-break text differently.
8. **State and roles for tables and tabs.** `checked`, `expanded` and `selected`
   are node state; `row`, `columnheader`, `rowheader`, `cell`, `tablist` and
   `tab` complete the roles needed by the V1 primitives.
9. **Typed WIT.** The live ABI is the typed `taracea:app/guest@1` world;
   `wit-bindgen`/`jco` generate the bindings. `list<u8>` remains only for opaque
   operation parameters and results. There is no hand-written codec and no
   separate wire version.
10. **`headless` platform and full limits.** The test host is a first-class
    context value, and limits cover updates, nodes, depth, children, strings and
    effects.

## Versioning

**Spelling.** `taracea:app/guest@1` denotes the major-1 ABI family. The concrete
WIT package is `taracea:app@1.0.0`. The toolchain may expose the produced
component as `root:component` importing `taracea:app/types@1.0.0`; the `guest`
world name is a tooling and ABI-family label. A host validates the imported
interface package, its major and supported minor, and the exported `init` and
`dispatch` signatures. `@1` is shorthand in prose, the envelope and the registry,
not a valid package version on its own.

- **ABI major** (`taracea:app/guest@1`): the semantic contract. Immutable.
  Breaking changes create `taracea:app/guest@2`.
- **ABI minor** (`1.x`): additive features that a host may or may not support.
  An app that needs a minor can check `Context` or fail at the first use.
- **Engine version**: part of the host profile; a host with a different layout
  engine MUST pass the same golden geometry or declare itself incompatible.

## Conformance

Every contract ends with a checklist. The shared suite lives in
`taracea-conformance` and covers:

- scripted apps and golden trees;
- golden effects and asynchronous result scripts;
- golden geometry for pixel and cell profiles;
- a deterministic command trace per host;
- fuzzing of the tree and effect validators;
- limit and failure-path tests: oversized trees, invalid variants, cycles,
  orphans, duplicate keys, missing nodes.

A host is conformant when the suite passes and its host-feature claims are true.

## Review and open items

- [open-items.md](open-items.md) — the register of every pending decision, with
  IDs, proposals, alternatives and triggers.
- [review.md](review.md) — the guided tour of the whole plan, stop by stop, with
  an accept/change/defer decision per stop.
- [naming.md](naming.md) — the registry of every public name, with status and
  alternatives. Names are decisions, not defaults.
- [../adr/0005-typed-wit.md](../adr/0005-typed-wit.md) — why the live ABI is
  typed WIT and not a byte frame.

The P0 block gates the start of Phase 1 and the decisions that shape the first
hosts: shared layout, artifact and trust, desktop V1, the typed WIT ABI, the
core/platform boundary, identity, context delivery, typed payloads, text metrics,
overflow, props, focus/scroll effects and the naming pass. P1 gates the first host
and V1; P2 covers packaging, governance, namespaces and release.
