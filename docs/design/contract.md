# The contract

The app and the host meet on one immutable interface: `taracea:ui@1`. The app is
data; the host is the interpreter.

## The app artifact

An app is a Rust crate compiled to a WebAssembly component:

```text
ui/
  Cargo.toml
  src/lib.rs      # state, view, update
  app.wasm        # built artifact
```

The host loads the component, calls `init(context)` to receive the first tree,
then calls `event(event)` for every normalized input and receives
`update { tree, effects }`.

Two runtime modes share the contract:

| Mode | How the app runs | Trust | Use |
| --- | --- | --- | --- |
| Sandboxed | wasm component in wasmtime or the browser | untrusted | platforms, third-party apps |
| Embedded | the same crate linked natively | trusted | first-party product builds |

The ABI does not change between modes; only the runtime does. This keeps the
sandbox from being a permanent performance tax.

## The tree

The tree is a flat node table, not a recursive type. It is cheap to encode,
bounded, and safe for limits.

```text
tree {
  root: node-id
  nodes: [ { id, kind, role, props, children: [node-id] } ]
}
```

- `id` is the node's index in `nodes`; children always have a higher index than
  their parent (pre-order).
- A tree has exactly one root and every node is reachable from it. Cycles and
  orphans are invalid.
- Children are ordered.

### Kinds

The portable core for V1:

| Kind | Purpose |
| --- | --- |
| `view` | neutral container |
| `row` | horizontal flex container |
| `column` | vertical flex container |
| `spacer` | flexible space |
| `text` | run of text |
| `heading` | section heading |
| `button` | pressable action |
| `text-input` | single-line editable field |
| `table` | tabular data |
| `tabs` | tab strip |

A host that cannot implement a kind rejects the tree explicitly. Unknown kinds
are an error, never a silent no-op.

### Props

Props are semantic and portable. V1:

| Prop | Type | Meaning |
| --- | --- | --- |
| `text` | string? | text content |
| `label` | string? | accessibility label when text is not enough |
| `grow` | f32 | flex grow factor |
| `padding` | f32 | inner spacing, logical units |
| `gap` | f32 | spacing between children |
| `min_width` | f32 | minimum width hint |
| `min_height` | f32 | minimum height hint |
| `disabled` | bool | cannot be activated |
| `focusable` | bool | participates in keyboard focus |
| `autofocus` | bool | requests focus when the screen appears |

No colors, no fonts, no pixels, no platform handles. Theme is resolved by the
host from semantic roles.

### Roles

`none`, `heading`, `button`, `textbox`, `table`, `tablist`, `status`. Web maps
them to ARIA, desktop reuses the web mapping, the terminal maps them to focus
order and the status line. Per-node state (`checked`, `expanded`, `selected`) is
part of the first host release; adding it after `taracea:ui@1` ships would need a
new package version.

## Events

Hosts normalize platform input; the app never sees a DOM event, a key code or a
terminal escape sequence unless it asks for a key chord.

```text
event {
  kind: press | change | submit | focus | blur | key | pointer | resize | result
  node: node-id?
  request: u32?
  payload: string
}
```

- `press`, `change`, `submit`, `focus`, `blur` target a node.
- `key` carries a portable chord such as `ctrl+r`; only apps that ask receive it.
- `pointer` carries a transition (`enter`, `leave`, `move`) and exists only where
  the capability is set.
- `resize` carries the new viewport.
- `result` carries the correlation id of an effect.

## Effects

Effects are requests, never direct access. Every effect is asynchronous; the
host answers with a `result` event. The app's update loop stays a pure
`event -> update` function.

| Effect | Payload | Result |
| --- | --- | --- |
| `call` | `id`, `op`, `params` | `result { id, ok, payload }` |
| `navigate` | `route` | host-owned |
| `notify` | `text` | none |
| `clipboard` | `text` | none |
| `dialog` | `kind`, `payload` | `result { id, ... }` |
| `schedule` | `id`, `after_ms` | `result { id }` |

`call` reaches an operation through the embedder (the engine or the app's own
broker). The host never proxies arbitrary HTTP. Unknown operations fail the
effect, not the app.

### Async results

There is no `async` in the app and no second export. A result is just another
event. Timeouts and cancellation are host policy and surface as `result` events
with an error payload.

## Focus

The host owns focus. The app declares intent: `focusable`, `autofocus`, and (in
V1.1) tab order. The app receives `focus` and `blur` events and can request focus
through an effect. Without this, Tab diverges between a terminal and a desktop
window.

## Accessibility

Every node can carry a role and a label. The host derives its accessibility tree
from the semantic tree:

- Web: ARIA attributes on the DOM mirror.
- Desktop: the same DOM mapping inside the webview; `accesskit` when the native
  renderer exists.
- Terminal: focus order, a status line and readable text; no screen-reader tree.

An inaccessible primitive is a design bug, not a host bug.

## Capabilities

The host advertises what it can do in `context`. The app adapts; a host that
sets a capability must implement it or fail conformance.

| Capability | Web | Desktop | TUI |
| --- | --- | --- | --- |
| `hover` | yes | yes | no |
| `pointer` | yes | yes | no |
| `images` | yes | yes | no (alt text) |
| `animation` | yes | yes | no (snap) |
| `clipboard` | yes | yes | yes (OSC 52) |
| `dialogs` | yes | yes | no (inline) |

Color depth is a separate profile detail: truecolor, 256, 16 or mono for the
terminal; sRGB for pixels.

## Limits

The host enforces, before decoding or instantiating:

| Limit | Default |
| --- | --- |
| nodes per tree | 4096 |
| depth | 64 |
| payload | 1 MiB |
| children per node | 4096 |
| wasm memory / fuel | host-configured |

Exceeding a limit fails closed: the host rejects the payload or the instance,
never panics and never renders a partial tree.

## Encoding and versioning

- The wire is a versioned binary format with explicit tags, not declaration
  order. Strings are length-prefixed UTF-8; integers are varints; floats are
  little-endian `f32`.
- `WIRE_VERSION` changes when the spelling changes; the ABI package version
  (`taracea:ui@1`) changes only for a breaking contract change.
- `taracea:ui@1` is immutable. Additive changes ship as a new package version;
  a host advertises the range it accepts and rejects the rest.
- JSON is a development and inspector format, not the wire.

## What a host must implement

For every primitive: create, update, remove, apply props, apply theme, map input
to semantic events, own focus/scroll/selection/composition, execute effects,
enforce capabilities and limits, and reject unknown kinds with an explicit error.

That list is the conformance suite, not a suggestion.
