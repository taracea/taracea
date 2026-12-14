# Terminal host

> Normative interface: [`docs/contracts/host.md`](../contracts/host.md). The
> crate is `taracea-host-tui`.

The terminal host is the first real renderer. It consumes the validated semantic
tree, asks the shared engine for logical geometry, snaps that geometry to cells
and paints a reusable cell buffer. Focus and key routing are host-owned; the app
never sees a cell.

## What this slice covers

- A fixed `Screen` grid of `Cell { ch, attrs }` reused between frames.
- Cell snapping through `taracea_layout::snap_cells`; pixel and cell profiles
  therefore agree about order and proportions.
- Text painting from the engine's line ranges, truncated with `…` at the box.
- Wide glyphs as a glyph cell plus a continuation cell; the continuation has no
  glyph and never reaches the terminal.
- Attribute-only styling: bold headings and tabs, underline for the selected
  tab, dim for disabled subtrees, reverse video for the focus ring.
- Pre-order Tab order, `Shift+Tab`, disabled-subtree skipping, `autofocus`, the
  `focus` effect and keyed focus preservation across updates.
- Portable routing for `Tab`, `Shift+Tab`, `Enter` and `Space`; everything else
  becomes a `key` event for the focused node.
- ANSI frames with explicit row positioning, SGR runs and a final reset.
- A real backend: `crossterm` raw mode, alternate screen, hidden cursor, a
  one-row status line and terminal restoration on exit or unwind.
- The shared command trace (`create`, `update`, `remove`, `bounds`, `text`,
  `focus`, `paint`), built by `taracea-host-core` and shared with headless.
- Resize: recompute the current tree at the new viewport and deliver a `context`
  event to the app.
- Synchronous `call` execution through an embedder `Broker`,
  `TuiHost::dispatch_with` and the broker-aware terminal runners.
- Vertical scrolling for `overflow = scroll` containers, with clipping,
  PageUp/PageDown/Home/End, focus reveal and `scroll_to` effects.
- Minimal single-line text editing for a focused textbox: caret, insertion,
  Backspace/Delete, Left/Right/Home/End, `change` and `submit`.
- A sandboxed session: `WasmApp` presents a `taracea-wasm` instance as an `App`,
  so a validated wasm component runs through the same host loop.

## Screen model

The screen is a `Vec<Cell>` indexed by `y * width + x`. Painting clears the
buffer and rewrites it; no per-cell allocation happens. A wide glyph occupies
its own cell and marks the cell to its right as a continuation. `Screen::text`
renders the buffer for tests and keeps the wide glyph's column by emitting a
space for the continuation. `Screen::to_ansi` skips continuations, because the
terminal advances the cursor after the wide glyph itself.

Truncation is a host rule, not a layout rule: the engine reports the full line
and whether it overflowed; the renderer cuts at the node's right edge and puts
an ellipsis in the last usable cell. A wide glyph that does not fit becomes the
ellipsis, never half a glyph.

The focus ring is reverse video over the focused node's snapped rectangle. The
ring is decorative, is applied after text, and is never a pointer target.

## Focus

- Focusable means `focusable && !disabled`, and not inside a disabled subtree.
- Tab order is pre-order over focusable nodes and wraps in both directions.
- The first `autofocus` in pre-order wins on mount; otherwise no node is focused.
- A `focus` effect is applied after the tree is mounted; a missing, disabled or
  non-focusable target is ignored.
- Focus survives updates through a key when present, otherwise through a
  child-index path from the nearest keyed ancestor (or the root). Moving a keyed
  node therefore keeps focus; inserting an unkeyed sibling before a focused node
  may reset it, as [data.md](../contracts/data.md#identity) documents.
- When the focused node disappears, focus moves to the next focusable node at or
  after its old position, then to the last available node, then to none.
- Focus moves produce `blur` for the old node and `focus` for the new one. The
  host queues them and delivers them after the frame; `take_events` exposes the
  queue to callers that drive the app themselves.

## Key routing

| Chords | Host action |
| --- | --- |
| `Tab` | focus next, wrapping; emit `blur`/`focus` |
| `Shift+Tab` | focus previous, wrapping; emit `blur`/`focus` |
| printable, `Space`, `Backspace`, `Delete`, arrows, `Home`, `End` in a textbox | local edit; `change` for text changes |
| `Enter` in a textbox | `submit` with the current value |
| `Enter` on a button, tab or actionable focusable node | `activate` |
| `Space` on a button or tab | `activate` |
| `PageUp`, `PageDown`, `Home`, `End` outside a textbox | scroll the nearest container |
| anything else | `key` for the focused node, or no target |

`dispatch_key` routes a chord and delivers every resulting event to the app.
Chords with `Ctrl`, `Alt` or `Meta` are never consumed by focus traversal,
editing, scrolling or activation; they pass through as `key`.

## Scrolling

A node with `overflow = scroll` owns a vertical, cell-aligned offset. Painting
translates its descendants and clips them to the container rectangle and every
ancestor clip. The offset is keyed by identity, clamped when the content shrinks
and reported as a `scroll` command.

- Focus moves reveal the focused node with `nearest` alignment.
- `scroll_to` effects reveal their target with the requested alignment.
- `PageUp`/`PageDown` move by one page (the container height minus one row);
  `Home`/`End` go to the start/end.
- Horizontal offsets are represented and traced but stay zero until a view needs
  them. Virtualized tables remain deferred.

## Text editing

A focused textbox gets a host-owned edit state: the text, a caret and its
identity anchor. Typing inserts at the caret; `Backspace`/`Delete` remove a
character; `Left`/`Right`/`Home`/`End` move it. Text changes emit `change` with
the full value and `Enter` emits `submit`.

The caret is drawn as an underline cell, so it remains visible inside the
reverse-video focus ring. Selection, clipboard, IME composition, mouse placement
and multi-line editing are not implemented; the web host will delegate them to
native input elements and the terminal host will grow them incrementally.

## Backend and status line

`terminal::run` uses `crossterm` 0.29. It enables raw mode, enters the alternate
screen, hides the cursor and reserves the last row for a reverse-video status
line that names the focused role and label. A guard restores raw mode and the
main screen when the session returns or unwinds. Only `Press` events are mapped:
repeat and release are ignored for now, because a repeated `Enter` must not
activate twice.

`Context.viewport` is the content area above the status line. A resize recomputes
the current tree at the new viewport, keeps focus, commits an interim frame and
then delivers `Event::context` so the app sees the new context.

`Ctrl+Q` is the default quit chord; `TerminalOptions` can change it. Colour
detection reads `NO_COLOR`, `COLORTERM` and `TERM` into the context profile, but
the renderer has no palette yet, so frames are attribute-only.

Try the demo with:

```sh
cargo run -p taracea-host-tui --example demo
```

## Command trace

`taracea-host-core` owns `Command`, identity diffing and geometry emission. The
terminal host and headless consume the same functions, and a parity test compares
their full traces for the same demo and viewport. A focus-only frame re-emits the
frame's geometry plus `focus` and `paint`, so a trace has exactly one `paint` per
committed frame and the same geometry shape as headless. Scroll changes add one
`scroll` command per container after `focus`.

`theme` commands still wait for colour tokens.

## Calls

The host knows the `call` envelope but not an operation. `taracea-host-core`
defines `Broker`; the embedder implements it. The terminal host executes calls
synchronously after a committed frame: broker outcome, `result` event, next
update, and at most 32 rounds.

`run_new_with_broker` wires a real broker into the terminal loop. Without one,
calls fail with `NotSupported` so the app can render the failure instead of
hanging. The demo filesystem broker and its `fs.list` schema live in
[broker.md](broker.md); the guest component is `apps/files`.

`mount_with` is the start-up counterpart: it applies the first update and
executes any `call` effects the app returned from `start_update`. Apps that do
not override `start_update` mount exactly as before.

## Sandboxed apps

`WasmApp` in `taracea-wasm` adapts a `WasmHost` instance to the `App`
contract. The first snapshot runs the guest's `init`; later snapshots run
`dispatch`. Every tree and effect is validated before it reaches the host, so
the renderer, focus rules, scroll offsets and trace are identical for native and
sandboxed apps. The terminal host does not depend on wasmtime: the embedder
chooses the runtime.

`taracea-files-wasm-tui` is the files browser running from the wasm artifact.
`taracea-files-tui` runs the same app natively, which is useful when isolating a
host bug from the sandbox.

## Not in this slice

The following are deliberately deferred and stay visible in the roadmap:

- horizontal scrolling and virtualized tables;
- selection, clipboard, IME composition and mouse-driven caret placement;
- colour tokens and the truecolor / 256 / 16 / mono palette;
- mouse input; keys and focus only for now;
- `theme` trace commands;
- asynchronous calls, timeouts, cancellation and concurrent-call budgets.

The renderer and focus rules are backend-independent on purpose: they are tested
without a TTY, and the backend wraps them rather than owning them.

The sample app that exercises all of this is [files-app.md](files-app.md).
