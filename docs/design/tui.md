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
| `Enter` on a textbox | `submit` with the tree's value |
| `Enter` on a button, tab or actionable focusable node | `activate` |
| `Space` on a button or tab | `activate` |
| anything else | `key` for the focused node, or no target |

`dispatch_key` routes a chord and delivers every resulting event to the app.
Chords with `Ctrl`, `Alt` or `Meta` are never consumed by focus traversal or
activation; they pass through as `key`.

## Not in this slice

The following are deliberately deferred and stay visible in the roadmap:

- the terminal backend: raw mode, alternate screen, panic-hook restore and
  `crossterm` event decoding;
- scrolling (`Home`, `End`, `PageUp`, `PageDown`, `scroll_to`, clip offsets);
- text editing: caret, selection, composition, clipboard and host-owned paste;
- the status line with the focused role and label;
- colour tokens and the truecolor / 256 / 16 / mono profiles;
- the shared command trace (`create`, `update`, `remove`, `bounds`, `text`,
  `focus`, `scroll`, `theme`, `paint`);
- resize and context changes;
- the demo embedder's broker for `call`.

The renderer and focus rules are backend-independent on purpose: they are tested
without a TTY, and the backend wraps them rather than owning them.
