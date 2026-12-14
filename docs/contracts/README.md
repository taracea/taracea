# Contracts

Normative interfaces between the pieces of Taracea. The [design](../design/README.md)
explains why; these documents state what must be true.

**Status:** draft for review · 2026-12-14 · target: `taracea:app/component@1`

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are used as in RFC 2119.
A MUST without a conformance test is a TODO, not a contract.

## The pieces

```text
              ┌────────────────────────────────┐
              │ app (Rust → wasm component)    │
              │ state · view · update          │
              └───────────────┬────────────────┘
                              │ abi.md · data.md · wire.md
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
| [wire.md](wire.md) | encoders ↔ decoders | framing, byte spelling, tags, canonical rules, error taxonomy |
| [layout.md](layout.md) | host ↔ layout engine | text metrics, style derivation, geometry, line boxes, snapping |
| [host.md](host.md) | host ↔ platform | command trace, diffing, input, focus, scroll, effects, accessibility |

The executable form of the WIT surface lives in [`taracea-ui.wit`](taracea-ui.wit).

## Invariants

These hold across every contract:

1. **The app is data.** It has state, `view` and `update`. It never draws, never
   measures text, never reads a clock or a file, and never calls the host.
2. **The host is the interpreter.** It owns geometry, input normalization, focus,
   scrolling, selection, IME, theme resolution, accessibility and effect
   execution.
3. **Everything is bounded.** Frames, trees, strings, effects and runtime
   resources have limits. Unknown tags, kinds, roles or masks fail closed; no
   partial tree is ever rendered.
4. **Drift is a test failure.** The same scripted app, tree and input MUST produce
   the same logical command trace on every host. Hosts differ in resolution, not
   in structure.
5. **The major is immutable.** `taracea:app/component@1` does not change.
   Additive changes ship as a new minor; breaking changes are a new major.

## Precedence

When documents disagree, this order wins:

1. the contract in this directory;
2. the executable conformance suite;
3. the design documents;
4. code and comments.

The Rust types in `taracea-core` and `taracea-abi` MUST match [data.md](data.md)
and [wire.md](wire.md). If they do not, the code is wrong.

## Proposed refinements

The first design summary left several details open. This set of contracts
resolves them as follows; each item is a proposal for review.

1. **Core minimum.** The UI core has `init` and `dispatch`, no `describe`, no
   manifest and no grants. The component world is the contract; identity,
   installation, grants, signatures and routing belong to the embedder. Platform
   authority is a V2 profile, outside `taracea:app/component@1`.
2. **Context on every call.** `init` and `dispatch` both receive the current
   `Context`. A single `context` event replaces the standalone `resize` event;
   the app reads viewport, scale, theme and host features from the argument.
3. **Node keys and action ids.** `Node.key` is a stable identity for host state
   (focus, scroll, selection); `Props.action` is the app-defined intent echoed
   by `press`, `change` and `submit`. Frame-local `NodeId`s are for geometry and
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
9. **Bytes behind a minimal WIT shim.** The live ABI is the versioned byte
   contract; WIT exposes only `list<u8>` in and out. One contract serves wasm and
   native link, is bounded and fuzzable, and does not depend on generated
   bindings.
10. **`headless` platform and full limits.** The test host is a first-class
    context value, and limits cover frames, nodes, depth, children, strings and
    effects.

## Versioning

- **ABI major** (`taracea:app/component@1`): the semantic contract. Immutable.
  Breaking changes create `taracea:app/component@2`.
- **ABI minor** (`1.x`): additive features that a host may or may not support.
  An app that needs a minor can check `Context` or fail at the first use.
- **Wire version** (`WIRE_VERSION`, `u16`): the byte spelling. It changes on any
  spelling change and is checked before decoding. Tags are never reused.
- **Engine version**: part of the host profile; a host with a different layout
  engine MUST pass the same golden geometry or declare itself incompatible.

## Conformance

Every contract ends with a checklist. The shared suite lives in `taracea-spec`
and covers:

- scripted apps and golden trees;
- golden effects and asynchronous result scripts;
- golden geometry for pixel and cell profiles;
- a deterministic command trace per host;
- fuzzing of every decoder;
- limit and failure-path tests: oversized frames, unknown tags, cycles,
  orphans, duplicate keys, missing nodes.

A host is conformant when the suite passes and its host-feature claims are true.

## Review and open items

- [open-items.md](open-items.md) — the register of every pending decision, with
  IDs, proposals, alternatives and triggers.
- [review.md](review.md) — the guided tour of the whole plan, stop by stop, with
  an accept/change/defer decision per stop.
- [naming.md](naming.md) — the registry of every public name, with status and
  alternatives. Names are decisions, not defaults.

The P0 block gates Phase 1: shared layout, artifact and trust, desktop V1, the
byte ABI, the core/platform boundary, identity, context delivery, typed payloads,
text metrics, overflow, props, focus/scroll effects and the naming pass. P1 gates
the first host and V1; P2 covers packaging, governance, namespaces and release.
