# The contract

The app and the host meet on one immutable ABI family:
`taracea:app/guest@1`. The app is data; the host is the interpreter.

This page is the overview. The normative definitions live in
[`docs/contracts/`](../contracts/README.md): [ABI](../contracts/abi.md),
[data](../contracts/data.md), [goldens](../contracts/goldens.md),
[layout](../contracts/layout.md) and [host](../contracts/host.md). The scope
boundary is in [scope.md](scope.md): Intents, capability grants, operation
schemas and payload encodings belong to the embedder.

## The app artifact

An app is a Rust crate compiled to a WebAssembly component:

```text
app/
  Cargo.toml
  src/lib.rs      # state, view, update
  app.wasm        # built artifact
```

The host validates the component type, then calls `init(context)` for the first
tree and `dispatch(context, event)` for every normalized input. Each call returns
a `tree` plus `effects`. There is no manifest in the UI core: identity, grants and
signatures belong to the embedder.

Two runtime modes share the contract:

| Mode | How the app runs | Trust | Use |
| --- | --- | --- | --- |
| Sandboxed | wasm component in wasmtime or the browser | untrusted | platforms, third-party apps |
| Embedded | the same crate linked natively | trusted | first-party product builds |

The ABI does not change between modes; only the runtime does. This keeps the
sandbox from being a permanent performance tax.

Both modes are local: the app, the layout and the rendering run in the same host.
A service that exposes a UI to remote clients is an embedder projection on top of
a host, not a third runtime mode; see [scope.md](scope.md#placement).

## The data

The tree is a flat, pre-order node table, not a recursive type. It is cheap to
validate, bounded and safe for limits.

```text
tree {
  root: node-id
  nodes: [ { id, key?, kind, role, state, props, children: [node-id] } ]
}
```

- `id` is the node's index; children have a higher index than their parent.
- `key` is the stable identity the host uses for focus, scroll and selection.
- `action` is the app intent echoed by `activate`, `change` and `submit`.
- A tree has exactly one root and every node is reachable from it.
- Children are ordered.

The portable core for V1 is `container`, `row`, `column`, `spacer`, `text`, `heading`,
`button`, `textbox`, `table` and `tablist`. Props are semantic: layout intent,
text, labels, state and actions. There are no colors, fonts, pixels, borders,
margins or platform handles.

Events are normalized (`activate`, `change`, `submit`, `focus`, `blur`, `key`,
`pointer`, `context`, `result`). Effects are requests (`call`, `focus`,
`scroll_to`, `notify`, `clipboard`, `dialog`, `schedule`). Every asynchronous
effect answers with a `result` event correlated by a request id. Routing is
embedder-owned and is not an app effect.

## One geometry

The app never measures text or queries a rectangle. The host runs the shared
engine and supplies metrics; the engine returns logical rectangles and text line
boxes; the host snaps them to pixels or cells.

This is the bet: a terminal and a panel must agree about order, proportions and
wrapping, so layout cannot be delegated to CSS, Yoga and a native toolkit. The
cost is a positioned DOM mirror on the web and explicit text/IME/selection work;
[ADR 0002](../adr/0002-shared-layout.md) records it.

## What is normative

| Document | Settles |
| --- | --- |
| [contracts/abi.md](../contracts/abi.md) | lifecycle, WIT surface, trust, errors, versions |
| [contracts/data.md](../contracts/data.md) | context, tree, events, effects, host features, limits |
| [contracts/goldens.md](../contracts/goldens.md) | JSON projection, canonical rules, validation |
| [contracts/layout.md](../contracts/layout.md) | metrics, style derivation, text lines, snapping |
| [contracts/host.md](../contracts/host.md) | trace, diff, input, focus, scroll, effects, a11y |

When this page and a contract disagree, the contract wins.

## Non-negotiables

- Unknown kinds, roles, tags or masks fail closed; no partial tree is rendered.
- The host owns focus, scrolling, selection, IME, theme and accessibility.
- The app never blocks: time, randomness and I/O go through effects (`schedule`
  and `call`).
- `taracea:app/guest@1` is immutable; additive changes are a new minor,
  breaking changes a new major.
- Drift is a failing test: one scripted app, one command trace, three hosts.
