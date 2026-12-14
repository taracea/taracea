# Host: the interpreter

A host is a trusted local interpreter that turns a semantic tree into one medium.
The app instance runs inside the host, so nothing is sent to a remote renderer.
The host embeds no app logic, reads no app source and never inspects app state. It
is the same contract for terminal, web, desktop and headless.

## The sandboxed runtime

`taracea-wasm` loads a component with wasmtime, checks the imported
`taracea:app/types@1.0.0` interface and the `init`/`dispatch` exports, and returns
validated updates. A medium host combines the loader with its own rendering;
embedded mode links the same app crate natively.

## Responsibilities

| Area | The host owns |
| --- | --- |
| artifact | load, validate, instantiate, unload |
| geometry | call [layout.md](layout.md), snap, store rects |
| widgets | create, update, move, remove, paint |
| input | normalize platform input, serialize calls, target resolution |
| focus | focus set, Tab order, focus ring, focus events |
| scrolling | scroll offsets, clipping, scroll-to |
| text editing | caret, selection, composition, clipboard |
| theme | resolve semantic tokens, color profiles |
| accessibility | derive the a11y tree from roles, labels and state |
| effects | broker, host-feature check, timeout, result events |
| limits | update, tree, effect, runtime and concurrency budgets |
| diagnostics | trace, errors, inspector data |

The host MUST NOT:

- read or link the app's state;
- patch a tree before validating it;
- render a partial tree after an error;
- synthesize events the platform did not produce;
- hide a failed host feature.

## Command trace

Every host emits the same logical command sequence for the same tree and input.
The trace is the cross-host conformance surface; screenshots are host-specific.

```json
{"seq": 0, "op": "create", "node": 0, "parent": null, "index": 0, "kind": "container"}
```

| Op | Fields | Meaning |
| --- | --- | --- |
| `create` | `node`, `parent`, `index`, `kind` | a widget was created |
| `update` | `node`, `role`, `state`, `props` | semantic props were applied |
| `remove` | `node` | a widget was removed |
| `bounds` | `node`, `x`, `y`, `w`, `h` | logical rect from the engine |
| `text` | `node`, `lines`, `overflow` | logical line boxes, byte ranges and overflow |
| `focus` | `node` or `null` | host focus changed |
| `scroll` | `node`, `x`, `y` | scroll offset changed |
| `theme` | `theme`, `color` | resolved theme/profile changed |
| `paint` | none | one committed frame |

Rules:

- `seq` starts at `0` and increases by one.
- `x`, `y`, `w`, `h` and line boxes are **logical** units, so the trace is
  comparable across media. Snapped rects live in host-specific goldens.
- Commands are emitted in this order per frame: removals (reverse pre-order),
  creations (pre-order), updates (pre-order), bounds (pre-order), text
  (pre-order), focus, scroll, theme, paint.
- A host MAY batch internally, but it MUST emit the logical sequence and exactly
  one `paint` per committed frame.
- A host that reorders, drops or adds a command fails the shared trace. This is
  the drift detector.

## Identity and diffing

`NodeId` is frame-local; `key` is identity. The host diffs the previous tree
against the next one:

1. Build an identity map: `key` when present, otherwise `(parent identity,
   index)`.
2. Remove widgets whose identity is absent, in reverse pre-order.
3. Create widgets whose identity is new, in pre-order.
4. Update role, state and props for identities present in both.
5. Move a widget when its identity changed position; keep its state.
6. Apply bounds and text after the tree is complete.

Consequences:

- A changed `key` is a removal plus a creation, not an update.
- Moving a keyed node preserves focus, scroll and selection.
- Inserting an unkeyed sibling before a focused node may move that focus; the
  conformance suite documents this as the cost of not keying.
- Widget state (focus, scroll, selection, caret) is keyed by identity and dropped
  with it.
- A focusable or scrolled node SHOULD have a `key`. The conformance suite emits a
  warning when such a node has siblings and no key; the tree stays valid. Making
  the key mandatory is a later, stricter rule.
- A tree is mounted only after it passes [data.md](data.md#tree) validation and
  the [limits](data.md#limits). A rejected tree leaves the previous frame intact
  and unloads the app.

## Input normalization

The host maps platform input to the events in [data.md](data.md#events). The app
never sees a raw key code, a DOM event or an escape sequence.

| Input | With a focused text input | Otherwise |
| --- | --- | --- |
| printable char, no ctrl/alt/meta | insert / replace selection → local edit | `key` chord if it is a shortcut, else `key` |
| `Ctrl`/`Alt`/`Meta` + printable | `key` chord (host editing shortcuts excepted) | `key` chord |
| `Enter` | `submit` with the value | activate the focused node → `activate` |
| `Space` | insert a space | activate the focused node → `activate` |
| `Tab` / `Shift+Tab` | move focus (never inserts a tab) | move focus |
| arrows, `Backspace`, `Delete` | edit / move caret | `key` |
| `Home`, `End` | edit / move caret | scroll the nearest container, else `key` |
| `PageUp`, `PageDown` | `key` | scroll the nearest container, else `key` |
| `Home`, `End`, `PageUp`, `PageDown` + any modifier | edit / move caret | `key` |
| `Escape` | `key` | `key`; a host dialog consumes it |
| `F1`..`F24` | `key` | `key` |
| modifier alone | nothing | nothing |

Canonicalization:

- `Cmd` on macOS becomes `meta`; `Win`/`Super` elsewhere becomes `meta`.
- Modifier order is `ctrl+alt+shift+meta`; the structured chord is the WIT form,
  the string form is diagnostic only.
- `AltGr` that produces a character is text, not a chord, even if the platform
  reports it as `Ctrl+Alt`.
- Dead keys and IME composition produce no event until the text is committed.
- Key repeat MAY repeat text editing and arrow movement. It MUST NOT repeat
  activation, `submit` or focus traversal.
- `key` events are only for chords the host does not consume.

Reserved chords:

- Each host publishes the chords it cannot deliver. A reserved chord is never a
  `key` event; the host documents it and the app offers an alternative.
- Web: the browser owns `Ctrl`/`Cmd` with `R`, `W`, `T`, `N` and `L`, and often
  `K`. A web host does not claim them.
- TUI: the host disables `IXON` and `ISIG`, or documents them, so `Ctrl+S`,
  `Ctrl+Q` and `Ctrl+Z` reach the app.
- Desktop: OS and embedder global shortcuts are shell behavior, not app `key`
  events.

Keyboard scrolling:

- Unmodified `PageUp`, `PageDown`, `Home` and `End` scroll the nearest container
  when focus is outside a text input; with any modifier they are `key` events.
- The host emits `scroll` for the resulting offset change.
- `scroll_to`, not a key event, is how the app requests a specific reveal.

Activation:

- A `button` or `tab` is activated by click, `Enter` or `Space` (press, not
  repeat).
- A focusable node with an action is activated by `Enter`; `Space` activates only
  buttons and tabs.
- Activation emits one `activate` with the node, key and action.
- A disabled node or a node inside a disabled subtree emits nothing.

Pointer:

- Emitted only with the `pointer` feature.
- `enter`/`leave`/`move` with viewport logical coordinates.
- A primary click on an actionable node is an `activate`, not a separate down/up
  pair in V1.
- Drag, wheel and multi-touch are not app events in V1; the host owns wheel
  scrolling.

Target resolution:

- Hit testing uses the latest committed tree, the snapped rects, the current
  scroll offsets and the clip of each ancestor.
- The topmost node in paint order (pre-order, later siblings on top) whose border
  box contains the point wins. A node outside an ancestor's `clip` or `scroll`
  clip is not a target.
- Host dialogs and scrollbars capture input first; a click on one is not an app
  event. The focus ring is decorative and never a target.
- `pointer` events target the topmost visible node, including disabled nodes.
- `activate` targets the node under the pointer when it is enabled and has an
  `action`; otherwise it walks up to the nearest enabled ancestor with an
  `action`. If none exists, the host consumes the click with no event.
- A disabled node and its descendants are not activation targets.
- When the tree or a scroll offset changes under a stationary pointer, the host
  recomputes the target and emits `leave`/`enter` as needed.

Context:

- A viewport, scale, theme, host-feature, color, cell or reduced-motion change
  emits one `context` event with the new context.
- The host MAY coalesce rapid changes but MUST deliver the final state.
- The host SHOULD lay out the current tree at the new viewport as an interim
  frame; it MUST NOT render a stale viewport indefinitely.

Queueing and stale targets:

- App calls are serialized. Input received during an update is queued.
- Results from effects enqueue when they complete and may interleave with input.
- An event is resolved against the latest tree the app produced. If the target
  disappeared, the host drops the event with a diagnostic; `key` and `action`
  preserve intent across tree changes.
- The host MUST NOT deliver an event for a tree the app has not produced.

## Focus

The host owns focus; the app declares intent.

- Focusable: `focusable && !disabled`, and not inside a disabled subtree.
- Tab order is pre-order over focusable nodes; `Tab` wraps forward, `Shift+Tab`
  wraps backward.
- `autofocus` requests focus on the first mount; if several nodes request it, the
  first in pre-order wins. If none, no node is focused.
- A `focus` effect focuses its target after the new tree is mounted. A target
  that is missing, disabled or not focusable is a diagnostic, not an event.
- Moving focus emits `blur` for the old node (if any) and `focus` for the new one.
- When focus moves by `Tab`, `autofocus` or a `focus` effect, the host reveals the
  focused node in its nearest scroll container with `nearest` alignment. If the
  offset changes, it emits `scroll`.
- If the focused node disappears, focus moves to the next focusable node after
  its old position, then the previous one, then none; the host emits the
  corresponding events.
- A modal host dialog traps focus; the app does not receive focus events for
  widgets behind it.
- The focus ring is host-drawn and uses the host's focus token. The app cannot
  color or size it.
- TUI: the focus ring is a cell style (reverse/underline) and the status line
  carries the focused role and label. TUI reserves one row for the status line;
  `Context.viewport` is the content area above it.

## Scrolling

- `overflow = visible` lets content paint outside the box; the medium may still
  clip at the window.
- `overflow = clip` cuts at the node's box.
- `overflow = scroll` makes the host scroll the content; the offsets are host
  state keyed by node identity.
- The `Table` builder defaults to `overflow = scroll`; the app can override it.
- The engine lays out the full content; it does not virtualize. V1 is bounded by
  the node limit.
- `scroll_to` reveals a node inside its nearest scroll container with the
  requested alignment (`start`, `center`, `end`, `nearest`).
- The host preserves scroll per key and clamps it when content shrinks.
- Scrollbars are host-drawn overlays; they do not change layout. TUI draws them
  in the node's last column/row, pixel hosts draw thin overlays.
- Wheel scrolling scrolls the nearest scroll container under the pointer. V1 has
  no `visible_range` event and no virtualization; both are later, additive work.
- The app cannot query a scroll offset. `scroll_to` and `scroll` state survive
  tree updates by key.

## Text editing and IME

The app owns the value; the host owns the editing session.

- The host keeps caret, selection, composition and horizontal scroll per text
  input identity.
- Every committed edit (keystroke, paste, cut, drop) emits `change` with the full
  value. Composition updates do not.
- `Enter` emits `submit` with the current value. `Shift+Enter` is a `key` event;
  V1 inputs are single-line.
- The app's `value` is authoritative after each update. If it differs from the
  host's edit buffer, the host replaces the buffer, clamps caret and selection,
  and emits no extra `change`. If the app returns the old value, the edit is
  discarded.
- The host implements select-all, copy, cut and paste with the platform
  clipboard, subject to the `clipboard` feature. These four are the only host
  editing shortcuts.
- Clipboard content is plain text. A payload above 1 MiB is rejected with a
  diagnostic; the host never truncates silently and never accepts HTML.
- Undo/redo are not host shortcuts: `Ctrl+Z` and `Ctrl+Shift+Z` are delivered as
  `key` so the app, which owns the value, implements history. A host-local stack
  would diverge from app state.
- Web/desktop use a hidden input or textarea for IME and composition; the DOM
  mirror receives only committed text. TUI terminals commit text before the host
  sees it; the host inserts the characters it receives.
- A text input with no `action` still edits; the app must correlate `change` by
  node or key. The conformance suite warns because `action` is the intended
  correlation.

## Theme

The app names semantics, never colors. The host resolves these tokens:

| Token | Used for |
| --- | --- |
| `surface` | page/background |
| `surface_raised` | cards, panels |
| `text` | primary text |
| `text_muted` | secondary text |
| `accent` | selection, active tab, primary action |
| `accent_text` | text on accent |
| `danger` | errors and destructive actions |
| `focus` | focus ring |
| `selection` | text selection |
| `disabled` | disabled content |

- Pixel hosts emit CSS custom properties or the equivalent; TUI maps tokens to
  truecolor, 256, 16 or mono.
- `color` in `Context` is the profile the app can rely on for text/glyph choices;
  it does not let the app pick colors.
- `reduced_motion` disables interpolation on hosts that animate.
- Disabled, selected and focus states are host presentation; the app supplies
  the semantic state, not the style.

## Effects

Effects run after the new tree is mounted and laid out:

1. validate the tree;
2. diff and mount;
3. compute layout and snap;
4. apply immediate effects: `focus`, `scroll_to`, `notify`, `clipboard`;
5. paint;
6. start asynchronous effects: `call`, `dialog`, `schedule`.

| Effect | Host behavior |
| --- | --- |
| `call` | ask the embedder's broker, enforce a timeout, deliver one result |
| `focus` | focus after mount; missing/disabled target is a diagnostic |
| `scroll_to` | scroll the nearest container; no result |
| `notify` | transient host message; may be dropped under pressure |
| `clipboard` | write text if the host feature exists; otherwise diagnostic |
| `dialog` | host modal if the feature exists; otherwise `Err(NotSupported)` |
| `schedule` | timer; deliver one result after the delay |

Broker rules:

- The host never proxies arbitrary HTTP and never invents operations.
- The embedder decides which operations an app may call; the UI core has no
  manifest and no grants. A denial is `Denied`; an unknown operation is
  `NotFound`.
- The payload encoding is the embedder's concern. The reference V1 convention is
  UTF-8 JSON; the host does not decode either side.
- A call timeout is `Err(Timeout)`; unloading the app cancels pending calls and
  drops their results.
- The host limits concurrent calls per app; excess calls queue or fail.
- The host logs the instance, operation and request id with every denial,
  timeout and failure.

## Accessibility

The semantic tree is the only accessibility source. There is no parallel model.

| Semantic | Web/desktop | TUI |
| --- | --- | --- |
| role | ARIA role | status line label; focus order |
| `label` / `text` | accessible name | status line |
| `checked` / `expanded` / `selected` | ARIA state | textual state in the status line |
| `disabled` | `aria-disabled` | dimmed; skipped by focus |
| focus | DOM focus + ring | ring + status line |
| `status` | ARIA live polite | status line |
| `table`, `row`, `cell` | table semantics | rows and cell order |
| `tablist`, `tab` | tab semantics | selected marker |

Rules:

- Every actionable node SHOULD have a `label` or `text`; an unnamed button is a
  conformance warning in V1.
- Every action reachable by pointer MUST be reachable by keyboard.
- Headings are level 2 in V1; heading levels are an open item.
- TUI has no screen-reader tree; it exposes role/label/state in the status line
  and keeps a sensible focus order. It MUST NOT claim `screen_reader`.
- A host that claims `screen_reader` MUST expose the semantic tree, not a
  separate hand-built one.

## Host features and degradation

| Feature | Web | Desktop | TUI |
| --- | --- | --- | --- |
| `hover` | yes | yes | yes (mouse capture) |
| `pointer` | yes | yes | yes (mouse capture) |
| `clipboard` | yes | yes | maybe (OSC 52) |
| `dialogs` | yes | yes | no |
| `screen_reader` | yes | yes | no |

Degradation rules:

| Situation | Rule |
| --- | --- |
| unknown kind | reject the tree; never ignore |
| hover/pointer without the feature | do not emit the event |
| dialog without `dialogs` | `Err(NotSupported)`; do not silently inline |
| text too wide | ellipsis; wrap only where allowed |
| interactive target smaller than a cell | grow to one cell |
| clipboard without the feature | diagnostic; the app should have checked |

`images` and `animation` are not V1 features; their degradation rules arrive with
the primitives. Native menus, tray, DnD and deep links are host-side shell
features, not app-visible features in V1.

Silent degradation is a conformance failure.

## Performance

- TUI budget: a 200×60 frame in one pass; no per-cell allocation in the hot loop.
- Pixel budget: a 4096-node panel recomputes in at most 16 ms on the reference
  machine; 60 Hz with dirty subtrees is Phase 6 work, not a V1 requirement.
- Diffing is keyed; a frame that recreates every widget because identities are
  unstable is a bug, not a performance tuning problem.
- Layout and text shaping are cached per frame; the host does not re-shape the
  same run twice.
- Effects never block input; a slow operation is asynchronous and correlated.

## Conformance checklist

- [ ] The shared trace for a scripted app matches on every host.
- [ ] Every kind is created, updated, moved and removed with stable identity.
- [ ] Focus survives a keyed update and moves correctly when the target vanishes.
- [ ] Tab order is pre-order, wraps, and skips disabled subtrees.
- [ ] Text editing commits `change`, submits on `Enter`, and never leaks
      composition.
- [ ] Undo/redo reach the app as `key` chords; the host has no local history.
- [ ] Reserved chords are documented and never delivered as `key`.
- [ ] Pointer events appear only with the feature.
- [ ] `context` is delivered for every viewport/scale/theme/host-feature change.
- [ ] `scroll` state survives a keyed update and clamps on shrink.
- [ ] Every effect produces at most one result; failures are explicit or
      diagnostic.
- [ ] Denied and unsupported effects are explicit and auditable.
- [ ] A denied operation returns an error result; there is no grant manifest in
      the UI core.
- [ ] ARIA/status-line output matches roles, labels and state.
- [ ] Unknown kinds, bad trees and oversized updates fail closed.
- [ ] The terminal snap never produces a zero-size interactive target.
- [ ] No app action is pointer-only.
- [ ] The host trace is deterministic across runs.

## Open items

- Table virtualization and `visible_range`, deferred to V1.1.
- Heading levels and richer table semantics.
- IME edge cases on Linux terminals and web workers.
- Native GPU host: `vello` + `parley` + `accesskit`, behind an ADR.
- A native menu/tray event schema; V1 keeps them host-side.
- Paste size limits and clipboard sandboxing.
- Platform authority, operation grants and signatures: V2 platform profile,
  outside `taracea:app/guest@1`.
