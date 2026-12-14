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
- Semantic styling from the contract's ten tokens: bold headings, accent tabs,
  muted status text, a focus ring, dim/disabled content and a themed surface.
- Resolved palettes for truecolor, 256, 16 and mono. Mono degrades to
  attributes; every other profile resolves the same tokens to indexed or RGB
  colors.
- Pre-order Tab order, `Shift+Tab`, disabled-subtree skipping, `autofocus`, the
  `focus` effect and keyed focus preservation across updates.
- Portable routing for `Tab`, `Shift+Tab`, `Enter` and `Space`; everything else
  becomes a `key` event for the focused node.
- ANSI frames with explicit row positioning, SGR runs and a final reset.
- A real backend: `crossterm` raw mode, alternate screen, hidden cursor, mouse
  capture, a one-row status line and terminal restoration on exit or unwind.
- The shared command trace (`create`, `update`, `remove`, `bounds`, `text`,
  `focus`, `scroll`, `theme`, `paint`), built by `taracea-host-core` and shared
  with headless.
- Resize: recompute the current tree at the new viewport and deliver a `context`
  event to the app.
- Synchronous `call` execution through an embedder `Broker`,
  `TuiHost::dispatch_with` and the broker-aware terminal runners.
- Vertical scrolling for `overflow = scroll` containers, with clipping,
  PageUp/PageDown/Home/End, focus reveal and `scroll_to` effects.
- Minimal single-line text editing for a focused textbox: caret, insertion,
  Backspace/Delete, Left/Right/Home/End, `change` and `submit`.
- Mouse hit testing, enter/leave/move pointer events, click focus and
  activation, and wheel scrolling of the nearest container.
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

## Pointer

The terminal enables mouse capture for the session and disables it on exit. A
cell position becomes logical viewport coordinates with the host's cell metrics;
the host never sees a raw terminal mouse event.

- Hit testing walks the committed tree in reverse pre-order and uses the snapped
  rects, the current scroll offsets and every ancestor clip, so the topmost
  visible node wins.
- Moving the pointer emits `enter` and `leave` only when
  `host_features.pointer` is set. Moves inside the same node are coalesced so a
  high-rate mouse cannot force an app update per pixel. The last position is
  remembered, so a tree or scroll change under a stationary pointer refreshes
  enter/leave.
- A primary click focuses the nearest focusable ancestor of the target. It then
  activates the target or the nearest enabled ancestor with an action; a textbox
  is focused but not activated.
- The wheel scrolls the nearest scroll container under the pointer by three
  rows per notch and emits `scroll`; wheel and drag are host input, not app
  events.
- `TuiHost::pointer`, `click` and `wheel` are the backend-independent entry
  points; the `crossterm` loop only converts positions.

## Scrolling

A node with `overflow = scroll` owns cell-aligned `(x, y)` offsets. Painting
translates its descendants and clips them to the container rectangle minus the
offset and every ancestor clip. Offsets are keyed by identity, clamped when the
content shrinks and reported as a `scroll` command with both axes.

- Focus moves reveal the focused node with `nearest` alignment (vertical).
- `scroll_to` effects reveal their target with the requested alignment.
- The wheel scrolls vertically; `Shift`+wheel scrolls horizontally.
- `PageUp`/`PageDown` move by one page (the container height minus one row);
  `Home`/`End` go to the start/end.
- Horizontal extent walks descendants, because a row takes the container width
  while its cells hold the wide content. Caret-level horizontal reveal inside a
  textbox and virtualized tables remain deferred.

## Text editing

A focused textbox gets a host-owned edit state: the text, a caret, a selection
anchor and its identity anchor. Typing inserts at the caret; `Backspace`/`Delete`
remove a character or the selection; `Left`/`Right`/`Home`/`End` move it, and
holding `Shift` extends the selection. `Ctrl+A` selects all, `Ctrl+C` copies the
selection and `Escape` collapses it. Text changes emit `change` with the full
value and `Enter` emits `submit`.

The caret is drawn as an underline cell and the selection paints with the
`selection` token, so both stay visible inside the focus ring.

The host keeps no platform dependency: a copy or cut lands in
`TuiHost::take_clipboard` and the backend writes it with OSC 52. Terminals
cannot be probed reliably, so writing (and therefore cut) stays off unless the
embedder opts in with `TARACEA_OSC52=1`. Paste arrives as a bracketed-paste event
from the terminal, is normalized to a single line, capped at 1 MiB and inserted
as one `change`. IME composition, mouse-driven caret placement and multi-line
editing are still pending; multi-line needs a new ABI field.

## Theme and color

The host resolves the contract's ten semantic tokens; the app never names a
color. `Palette::resolve(theme, profile)` maps `surface`, `surface_raised`,
`text`, `text_muted`, `accent`, `accent_text`, `danger`, `focus`, `selection`
and `disabled` through the terminal theme and the detected color profile.

- `Theme::Terminal` keeps the terminal's own foreground and background and uses
  ANSI blue for accent and focus.
- `Theme::Light` and `Theme::Dark` use 256-color or RGB values and paint the
  screen surface; the status role uses `text_muted`, selected tabs use accent
  and accent text, and the focus ring uses the focus token.
- `ColorProfile::Mono` resolves every token to the default color and conveys the
  same roles with bold, dim, underline and reverse video.
- Ansi16 stays inside the 16 standard indices and emits the compact SGR forms;
  Ansi256 uses the extended palette; Truecolor and Srgb emit `38;2`/`48;2`
  sequences.

`TuiHost::set_theme` rebuilds the palette and repaints without recomputing
layout. The trace emits one `theme` command only when the resolved theme or
profile changes. `surface_raised` and `danger` are resolved and available to
hosts, but the current primitives do not yet need them.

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

`Ctrl+Q` is the default quit chord; `TerminalOptions` can change it. Color
detection reads `NO_COLOR`, `COLORTERM` and `TERM` into the context profile; the
palette resolves that profile when the host is constructed.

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
`scroll` command per container after `focus`; a theme or profile change adds one
`theme` command before `paint`.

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

## Performance

- `TuiHost::frame` increments only when a frame is committed. The terminal loop
  redraws only when it changes, so pointer moves and ignored keys do not repaint.
- An update whose tree is identical, whose focus is unchanged and that has no
  effects is a no-op: no layout, paint or new trace.
- Moves inside the same pointer target are coalesced. Hover transitions still
  deliver enter/leave to an app that observes them.
- Layout remains a full O(n) pass; the V1 ceiling is 4096 nodes. The sample app
  is far below it, and an unchanged tree never enters the engine again.

## Not in this slice

The following are deliberately deferred and stay visible in the roadmap:

- horizontal scrolling and virtualized tables;
- IME composition and mouse-driven caret placement;
- asynchronous calls, timeouts, cancellation and concurrent-call budgets.

The renderer and focus rules are backend-independent on purpose: they are tested
without a TTY, and the backend wraps them rather than owning them.

The sample app that exercises all of this is [files-app.md](files-app.md).
