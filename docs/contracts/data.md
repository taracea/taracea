# Data: context, tree, events, effects

This document defines what crosses the ABI. The WIT interface `types` in
[`taracea-app.wit`](taracea-app.wit) is the schema; the Rust types in
`taracea-core` mirror it, and `wit-bindgen`/`jco` generate the bindings. There is
no hand-written byte codec.

## WIT mapping

- Records map to Rust structs, variants to Rust enums, flags to bitflags.
- `bytes` (`list<u8>`) appears only in `call-request.params` and `outcome.ok`;
  operation payloads are opaque and belong to the embedder's broker.
- `option<T>` maps to `Option<T>`; `list<T>` maps to `Vec<T>`.
- The WIT package version is the ABI version; there is no separate wire version.

## Conventions

- **Logical units** are device-independent pixels. They are finite `f32` values
  and are never negative when they name a size, offset, padding or gap.
- **`NodeId`** is a `u32` tree-local index. It addresses a node in the tree that
  was just produced; it is not an identity across updates.
- **`key`** is an app-chosen `u64` stable identity. It is what the host uses for
  focus, scroll and selection across updates.
- **`action`** is an app-chosen `u32` for UI events. It is echoed by activation
  events; it is not interpreted by the host. It is **not** an Android-style
  Intent and has no routing or capability semantics.
- Strings are UTF-8. The only control character allowed in content is `\n`
  (hard line break). Text MUST NOT contain `\t` or other control characters.
- Lists are ordered. Children are in visual order.

## Context

The host passes the current context to `init` and to every `dispatch` call. The
app MUST NOT cache it across calls.

```rust
pub struct Context {
    pub platform: Platform,          // tui | web | desktop | headless
    pub viewport: Size,              // logical units
    pub scale: f32,                  // logical → physical, > 0
    pub theme: Theme,                // light | dark | terminal
    pub host_features: HostFeatures, // what the medium can do, not authorization
    pub color: ColorProfile,         // mono | ansi16 | ansi256 | truecolor | srgb
    pub cell: Option<CellMetrics>,   // Some on a terminal
    pub reduced_motion: bool,        // user preference; honored by hosts that animate
}

pub struct Size { pub width: f32, pub height: f32 }
pub struct CellMetrics { pub width: f32, pub height: f32 }
```

| Field | Rule |
| --- | --- |
| `platform` | `headless` is a real host for tests; it is not a degraded TUI. |
| `viewport` | TUI reports `columns × cell.width` by `rows × cell.height`, excluding the status-line row; pixel hosts report CSS logical pixels. |
| `scale` | `1.0` in a terminal; device pixel ratio on the web/desktop. |
| `theme` | Resolved by the host. The app never names a color. |
| `host_features` | What the medium can do. It is not a grant of app authority. |
| `color` | The terminal color profile or `srgb` for pixel hosts. |
| `cell` | Present exactly on TUI; used by the host for snapping, not by the app for layout. |
| `reduced_motion` | If true, a host that animates MUST render final states, not transitions. |

A context change (viewport, scale, theme, host features, color, cell, reduced
motion) is delivered as a `context` event with the new context argument. There is
no separate `resize` event.

The UI core has no manifest. The component world identifies the contract; app
identity, installation, grants and signatures belong to the embedder.

## Tree

```rust
pub struct Tree {
    pub root: NodeId,
    pub nodes: Vec<Node>,
}

pub struct NodeId(pub u32);

pub struct Node {
    pub id: NodeId,
    pub key: Option<u64>,
    pub kind: Kind,
    pub role: Role,
    pub state: NodeState,
    pub props: Props,
    pub children: Vec<NodeId>,
}

pub struct NodeState {
    pub checked: Option<bool>,   // tri-state: none, false, true
    pub expanded: Option<bool>,
    pub selected: Option<bool>,
}
```

### Structure

- `id` MUST equal the node's index in `nodes`.
- Nodes are stored in pre-order: every child has a higher index than its parent.
- Exactly one root; every node is reachable from it; no cycles or orphans.
- Children are ordered and addressed by `NodeId`.
- `nodes.len()` is bounded by the `max_nodes` limit; depth by `max_depth`;
  children per node by `max_children`.

### Identity

There are two identities and they are not interchangeable:

| Identity | Scope | Used by |
| --- | --- | --- |
| `NodeId` | one tree | geometry, host commands, diagnostics |
| `key` | app lifetime | host state (focus, scroll, selection), diffing, event intent |

A node with a `key` MUST have a unique key in the tree. The host MUST reject a
tree with duplicate keys. A node without a key is identified by its position
under its parent; inserting unkeyed siblings before it may reset its host state,
which is why focusable and scrolled nodes SHOULD be keyed.

`action` is separate from `key`: the host never uses it, and the app SHOULD make
it stable for the same intent. Reusing an action on two nodes is legal; both
events then carry the same action.

### Kinds

| Kind | Content | Children | Default role |
| --- | --- | --- | --- |
| `container` | none | any | `none` |
| `row` | none | any | `none` |
| `column` | none | any | `none` |
| `spacer` | none | none | `none` |
| `text` | `text` | none | `none` |
| `heading` | `text` | none | `heading` |
| `button` | `text` | none | `button` |
| `textbox` | `value` | none | `textbox` |
| `table` | none | `row` only | `table` |
| `tablist` | none | `button` with role `tab` | `tablist` |

Validation rules for composite kinds:

- `table` direct children MUST be `row` nodes. Each row's direct children MUST
  be `text` nodes with role `cell`, `columnheader` or `rowheader`, and a row MUST
  have at least one cell. A V1 table is a column of flex rows; there is no grid
  algorithm and no column model.
- `tablist` direct children MUST be `button` nodes with role `tab`. Exactly one
  child MUST have `state.selected = true`; zero or multiple selected tabs is
  invalid. The host renders the selected state. Tab content is app state, not a
  child of the tab strip.
- `button`, `text`, `heading`, `textbox` and `spacer` MUST have no children.
- A host MUST reject a tree that violates these rules. It MUST NOT drop the
  offending node and render the rest.

To align columns across rows, give the same cells the same `basis` or `grow`;
V1 has no column model.

A host that does not implement a kind rejects the tree explicitly. There is no
silent fallback for an unknown kind.

### Roles

| Role | Meaning | Typical mapping |
| --- | --- | --- |
| `none` | no explicit role | no ARIA role |
| `heading` | section heading | heading level 2 |
| `button` | activatable action | `button` |
| `textbox` | editable text | `textbox` |
| `table` | tabular data | `table` |
| `row` | table row | `row` |
| `columnheader` | column header cell | `columnheader` |
| `rowheader` | row header cell | `rowheader` |
| `cell` | data cell | `cell` |
| `tablist` | tab strip | `tablist` |
| `tab` | one tab | `tab` |
| `status` | transient status | `status` / ARIA live polite |

The role is semantic. The host maps it to its accessibility tree and to its
focus/status presentation. A kind's default role applies only when the app leaves
`role = none`; an explicit role wins. Roles that require a parent (`row`, `cell`,
`tab`) are validated by the host's accessibility pass, not by the tree validator.

### State

`checked`, `expanded` and `selected` are accessibility state, not visual props.
The host maps them to ARIA and to its own presentation:

- `checked` on a `button` or `tab`: toggle/selected state.
- `expanded` on a `button`: disclosure state.
- `selected` on a `tab`: the active tab.

The app owns the state; the host does not toggle it. A host MAY ignore state on a
role that cannot express it, but MUST NOT guess a different value.

Focus is host state, not node state. There is no `focused` prop.

### Props

```rust
pub struct Props {
    pub text: Option<String>,
    pub value: Option<String>,
    pub label: Option<String>,
    pub action: Option<u32>,

    pub grow: f32,                 // default 0
    pub shrink: f32,               // default 1
    pub basis: Basis,              // default auto
    pub padding: Thickness,        // default 0
    pub gap: f32,                  // default 0
    pub align: AxisAlignment,      // default stretch
    pub justify: ContentAlignment, // default start
    pub wrap: bool,                // default false
    pub overflow: Overflow,        // default visible

    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,

    pub disabled: bool,            // default false
    pub focusable: bool,           // default false
    pub autofocus: bool,           // default false
}

pub struct Thickness { pub top: f32, pub right: f32, pub bottom: f32, pub left: f32 }
pub enum Basis { Auto, Units(f32) }
pub enum AxisAlignment { Start, Center, End, Stretch }
pub enum ContentAlignment { Start, Center, End, SpaceBetween, SpaceAround, SpaceEvenly }
pub enum Overflow { Visible, Clip, Scroll }
```

`AxisAlignment` is cross-axis alignment and includes `Stretch`.
`ContentAlignment` is main-axis distribution and includes `SpaceEvenly`; it does
not include `Stretch`, because taffy treats `justify-content: stretch` as invalid
in flexbox.

| Prop | Applies to | Rule |
| --- | --- | --- |
| `text` | `text`, `heading`, `button` | leaf content; empty is allowed |
| `value` | `textbox` | current value; empty is allowed |
| `label` | any | accessible name; if `text` is also present, `label` wins |
| `action` | any | echoed by `activate`, `change`, `submit` |
| `grow` | any flex child | `>= 0`; `0` means no grow |
| `shrink` | any flex child | `>= 0`; `1` is the normal shrink factor |
| `basis` | any flex child | `Auto` or `>= 0` logical units |
| `padding` | `container`, `row`, `column`, `table`, `tablist` | `>= 0` per edge (`Thickness`) |
| `gap` | `container`, `row`, `column`, `table`, `tablist` | `>= 0` |
| `align` | `container`, `row`, `column`, `table`, `tablist` | cross-axis alignment (`AxisAlignment`) |
| `justify` | `row`, `column`, `table` | main-axis distribution (`ContentAlignment`) |
| `wrap` | `text`, `heading`, `row`, `column` | text wrap or flex wrap |
| `overflow` | `container`, `row`, `column`, `table`, `tablist` | `visible`, clip or host-owned scroll |
| `min_*` / `max_*` | any | `>= 0`; `min <= max` when both are present |
| `disabled` | any | disables the node and its descendants |
| `focusable` | interactive nodes | participates in Tab order |
| `autofocus` | focusable nodes | requests focus when first mounted |

Rejections:

- A prop that does not apply to a kind MUST be at its default; otherwise the
  tree is invalid. This keeps the schema honest and catches builder mistakes.
- `min_width > max_width` or `min_height > max_height` is invalid.
- `autofocus = true` on a non-focusable node is invalid.
- Text content is limited by `max_string`; the whole update by the node and
  effect limits.

Defaults with no tri-state:

- `Button` and `TextBox` builders set `focusable = true` by default. A raw tree
  that wants a non-focusable button sets `focusable = false`.
- `Button` and `TextBox` have host chrome (padding and minimum size) from
  [layout.md](layout.md#metrics); the app's `padding` does not apply to them.
  Wrap them in a container for extra spacing.
- The `Table` builder sets `overflow = scroll` by default. A raw table node that
  wants clipping or visible overflow sets it explicitly.
- `disabled` is inherited by descendants for interaction and focus traversal,
  but it is not copied into their props.

There are no colors, fonts, borders, margins, z-indices, absolute positions or
platform handles in V1. A need for one becomes an explicit host feature and a new
ABI minor, not an escape hatch.

## Events

```rust
pub struct Event {
    pub kind: EventKind,
    pub node: Option<NodeId>,   // target in the most recent tree
    pub key: Option<u64>,       // echo of Node.key, when present
    pub action: Option<u32>,    // echo of Props.action, when present
    pub request: Option<u32>,   // correlation id for results
    pub payload: EventPayload,
}

pub enum EventPayload {
    None,
    Text(String),
    Key(KeyChord),
    Pointer(PointerEvent),
    Result(Outcome),
}
```

| Kind | Target | Payload | Emitted when |
| --- | --- | --- | --- |
| `activate` | node | none | a button/tab or focusable node with an action is activated |
| `change` | node | full text | the value of a text input changes and is committed |
| `submit` | node | full text | Enter is pressed in a text input |
| `focus` | node | none | the host gives focus to a node |
| `blur` | node | none | the host takes focus from a node |
| `key` | focused node, if any | key chord | a portable chord is not consumed by the host |
| `pointer` | node | pointer | pointer enter/leave/move, only with the `pointer` feature |
| `context` | none | none | any `Context` field changed; read the context argument |
| `result` | none | outcome | an asynchronous effect completed |

Rules:

- Events are delivered in input order. Results from asynchronous effects MAY
  interleave with input events; the app correlates them by `request`.
- The host MUST NOT deliver an event that targets a node from a tree the app has
  not produced. Input received while an update is in flight is queued.
- The host MAY coalesce `pointer` move and `context` events. It MUST NOT coalesce
  `activate`, `change`, `submit`, `focus`, `blur` or `result`.
- `change` is sent on committed edits, paste and cut, never during IME
  composition. `submit` carries the current value so the app does not depend on a
  preceding `change` arriving first.
- `key` is sent for chords the host does not consume. Editing keys are consumed
  while a text input is focused. Modifier-only presses are not events.
- An `activate` event with no `action` is legal but useless to the app; the host
  still reports it for diagnostics.
- A `result` for an unknown, late or already-completed `request` is a host bug;
  the app SHOULD ignore it and MUST NOT panic.
- `focus`/`blur` may both be emitted when focus moves; a blur for the old node
  precedes the focus for the new one. If the focused node disappears, the host
  moves focus according to [host.md](host.md#focus) and emits the corresponding
  events.

### Key chords

```rust
pub struct KeyChord {
    pub code: KeyCode,
    pub modifiers: Modifiers,
}

pub enum KeyCode {
    Char(char),          // a printable Unicode scalar
    Enter, Escape, Tab, Backspace, Delete, Insert,
    Home, End, PageUp, PageDown,
    Up, Down, Left, Right, Space,
    F(u8),               // 1..=24
}

pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,      // Cmd on macOS, Win/Super elsewhere
}
```

The canonical string form is used in diagnostics and JSON goldens:

```text
ctrl+alt+shift+meta+<key>
```

Modifiers appear in that order, omitting absent ones. `<key>` is `a`..`z`,
`0`..`9`, a single printable character, `enter`, `escape`, `tab`, `backspace`,
`delete`, `insert`, `home`, `end`, `pageup`, `pagedown`, `up`, `down`, `left`,
`right`, `space`, or `f1`..`f24`. The string form is not the WIT form; it is a
debugging and test aid.

### Pointer

```rust
pub struct PointerEvent {
    pub transition: PointerTransition, // enter | leave | move
    pub x: f32,                        // logical units, viewport origin
    pub y: f32,
}
```

Pointer events exist only when `host_features.pointer` is true. Press and release
are reported as `activate` on the target; drag, wheel and multi-touch are out of
V1.

## Effects

An update returns an ordered list of effects. The host executes them after
mounting the new tree and reports asynchronous outcomes as `result` events.

```rust
pub enum Effect {
    Call { request: u32, op: String, params: Vec<u8> },
    Focus { node: NodeId },
    ScrollTo { node: NodeId, align: ScrollAlign },
    Notify { text: String },
    Clipboard { text: String },
    Dialog { request: u32, dialog: DialogRequest },
    Schedule { request: u32, after_ms: u64 },
}

pub enum ScrollAlign { Start, Center, End, Nearest }
```

| Effect | Result | Requires | Rule |
| --- | --- | --- | --- |
| `call` | yes | embedder broker | `op` is brokered by the embedder; `params` is opaque bytes |
| `focus` | no | — | target MUST exist in the new tree and be focusable and enabled |
| `scroll_to` | no | — | host scrolls the nearest scroll container to reveal the node; a missing node is a diagnostic |
| `notify` | no | — | transient message; host MAY drop it under pressure |
| `clipboard` | no | `clipboard` | writes plain text; payloads above 1 MiB are rejected with a diagnostic |
| `dialog` | yes | `dialogs` | host-owned modal; typed request |
| `schedule` | yes | — | host delivers a `result` after `after_ms` with an empty `Ok` payload |

### Requests and outcomes

```rust
pub enum Outcome {
    Ok { payload: Vec<u8> },
    Err { code: ErrorCode, message: String },
}

pub enum ErrorCode {
    Denied, NotSupported, NotFound, Invalid, Timeout, Cancelled, Failed,
}
```

- `request` is app-assigned, `u32`, and MUST be unique among in-flight requests.
  A duplicate id in one update or against an in-flight request is invalid; the
  host rejects the update. The host echoes it in the `result` event and delivers
  at most one result per request.
- The app MUST tolerate results arriving out of order and after later events.
- A correlated effect that is denied, unsupported or timed out returns
  `Err { code, .. }`. An uncorrelated effect (`notify`, `clipboard`, `focus`,
  `scroll_to`) cannot report failure; feature-gated effects such as `clipboard`
  require the app to check `Context.host_features`, and the host records a
  diagnostic.
- A host MUST NOT deliver a result after the app is unloaded.

### Dialogs

```rust
pub enum DialogRequest {
    Confirm { title: String, message: String },
    Message { title: String, message: String },
    OpenFile { title: String, filters: Vec<String> },
    SaveFile { title: String, suggested_name: String },
}
```

V1 dialog results use a UTF-8 payload:

| Dialog | `Ok.payload` | Cancel/dismiss |
| --- | --- | --- |
| `Confirm` | `"true"` or `"false"` for Yes/No | `Err(Cancelled)` |
| `Message` | empty | `Ok` with empty payload |
| `OpenFile` | chosen path | `Err(Cancelled)` |
| `SaveFile` | chosen path | `Err(Cancelled)` |

Cancel and dismissal return `Err(Cancelled)`; closing a `Message` returns `Ok`
with an empty payload. A host that cannot implement a dialog returns
`Err(NotSupported)`.

`filters` is a list of glob patterns such as `*.rs`; a host that cannot interpret
a pattern ignores it.

### Calls

`call` reaches an operation through the embedder's broker. The host does not
proxy arbitrary HTTP and does not know operation schemas:

- `op` is a dotted name such as `fs.list` or `services.status`.
- `params` and `Ok.payload` are opaque bytes; the broker and the app agree on
  their schema and encoding. The core does not require an encoding. The
  reference V1 convention is UTF-8 JSON, one value per payload; a broker that
  agrees on CBOR or another encoding is still conformant.
- The embedder's broker decides whether an operation is allowed; a denied
  operation fails with `Denied`. The UI core does not declare grants.
- An unknown operation fails with `NotFound`.
- The host enforces a timeout; expiry is `Err(Timeout)`.
- The host MUST NOT run more concurrent calls for one app than its configured
  budget; excess calls queue or fail with `Failed`.

### Ordering

- Effects are submitted in the order returned.
- `focus`, `scroll_to`, `notify` and `clipboard` are applied before the next
  input event is delivered.
- `call`, `dialog` and `schedule` run asynchronously; their results can arrive in
  any order.

## Host features

There are three layers, and only the middle one is a feature flag:

1. **Framework contract.** Kinds, events, effects and layout are mandatory. A
   host either implements them or is non-conformant; there is no feature flag for
   `table` or `activate`.
2. **Host features.** Optional abilities of the medium, advertised in
   `Context.host_features`. The app adapts to them.
3. **Embedder/platform.** Identity, grants, signatures, routing, Intents,
   native menus, tray, DnD and deep links belong to the embedder, not to this
   contract. `HostFeatures` is not an authority grant and not a service
   registry.

```rust
pub struct HostFeatures {
    pub hover: bool,
    pub pointer: bool,
    pub clipboard: bool,
    pub dialogs: bool,
    pub screen_reader: bool,
}
```

| Feature | Web | Desktop | TUI | Meaning |
| --- | --- | --- | --- | --- |
| `hover` | yes | yes | yes (mouse capture) | enter/leave transitions |
| `pointer` | yes | yes | yes (mouse capture) | position and movement |
| `clipboard` | yes | yes | maybe (OSC 52) | write text; paste is host-owned |
| `dialogs` | yes | yes | no | host-owned modal dialogs |
| `screen_reader` | yes | yes | no | an accessibility tree is exposed |

A host feature is a promise. A host that sets one MUST implement it or fail its
conformance suite. The app checks `Context.host_features` and adapts; effects are
still enforced independently.

`clipboard` means the app can write text and the host can paste into a textbox;
there is no app-level clipboard read in V1.

`images` and `animation` are not V1 flags: there is no image kind or animation
primitive yet. They return as additive features when the primitive exists.
Native menus, tray, DnD and deep links are embedder features; the app does not
receive their events in V1.

## Limits

The portable limits are the same in every host. A host MAY lower one; it MUST NOT
raise it without a new ABI version.

| Limit | Default |
| --- | --- |
| nodes per tree | 4096 |
| depth | 64 |
| children per node | 4096 |
| string length | 64 KiB per string |
| effects per update | 256 |
| concurrent calls per app | host-configured |
| wasm memory / fuel | host-configured |

Exceeding a limit fails the whole update. There is no partial render and no
best-effort tree.

## JSON goldens

The conformance kit and the inspector use a JSON mirror of these types:

- enums are kebab-case strings (`textbox`, `space-between`);
- options are `null` or the value;
- `NodeId` is a number; `key` is a number or `null`;
- bytes are base64 strings;
- floats are JSON numbers.

JSON is a review, golden and inspector format ([goldens.md](goldens.md)). It is
not the live boundary; the host receives typed WIT values directly.

## Compatibility

- Kinds, roles, event kinds, effect kinds, alignments and error codes are closed
  sets in `taracea:app/guest@1`. A new value is a new minor with host support;
  a host that does not know it rejects the update or the tree.
- New optional props are new `option<T>` fields; the builder supplies the
  default. A typed host that does not know a field rejects the component at the
  type boundary, so an app that uses a new field requires a host that supports the
  newer minor.
- Variant cases and enum values are never reused, renumbered or reinterpreted.
- Removing or renaming a field is a new major.
