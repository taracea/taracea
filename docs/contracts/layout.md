# Layout: shared geometry

The layout engine is the reason three hosts can share one interface. It lives in
`taracea-layout`, runs in the host, and is the only implementation of geometry.

## Inputs

```rust
pub struct LayoutRequest<'a> {
    pub tree: &'a Tree,
    pub viewport: Size,          // logical units
    pub metrics: &'a dyn Metrics,
}

pub fn compute(request: LayoutRequest<'_>) -> Result<Layout, LayoutError>;
```

A host that already validated the tree with its own limits calls
`compute_validated` instead; it checks the viewport and metrics but does not
validate the tree a second time. Validation is never skipped, only done once.

The app never calls this function and never sees its output. The host calls it
after every update and before it mounts or patches widgets.

The viewport is in logical units:

- **pixel hosts** pass CSS logical pixels; `Context.scale` converts to physical
  pixels at snap time;
- **TUI** passes `columns × cell.width` by `rows × cell.height`;
- **headless** passes whatever the test script says.

The engine has no notion of a color, a font, a DOM node or a terminal cell.

## Metrics

The host supplies two synchronous measurements. Shaping belongs to the host
because it is where platforms actually differ; line breaking belongs to the
engine because it must not.

```rust
pub trait Metrics {
    /// Shapes one paragraph (no `\n`) of text for a kind.
    fn shape(&self, kind: Kind, text: &str) -> ShapedText;

    /// Returns host chrome for a leaf kind.
    fn chrome(&self, kind: Kind) -> Chrome;
}

pub struct ShapedText {
    pub width: f32,          // sum of cluster advances
    pub height: f32,         // one line height
    pub ascent: f32,         // baseline distance from the line top
    pub clusters: Vec<Cluster>,
}

pub struct Cluster {
    pub byte_start: u32,     // relative to the shaped paragraph
    pub byte_end: u32,       // exclusive
    pub advance: f32,        // >= 0
}

pub struct Chrome {
    pub padding: Thickness,  // inside a button or text input
    pub min_size: Size,      // host minimum for the kind
}
```

Rules:

- `shape` MUST be deterministic for the same `(kind, text)`.
- Clusters MUST be grapheme clusters: the engine never splits one.
- `advance` is the advance width in logical units; zero-width combining marks are
  allowed.
- `height` and `ascent` are line metrics, constant for a kind.
- `chrome` returns zero padding and zero minimum for kinds that need none; edge
  padding and minimums are applied by the engine, not by the app.
- The host MUST have fonts loaded before the first layout. A web host awaits
  `document.fonts.ready`; a native host loads faces before `init`.
- Text is LTR in V1. Bidi and complex script reordering are Phase 8; a host MUST
  report the limitation rather than silently misorder text.

Host examples:

| Host | Clusters | Line height | Ascent |
| --- | --- | --- | --- |
| TUI | grapheme, `unicode-width` cells × cell width | cell height | configured baseline |
| Web | `Intl.Segmenter` + `canvas.measureText` | CSS/`fontBoundingBox` | font ascent |
| Native (later) | `parley` shaping | `parley` metrics | `parley` metrics |

## Box model

A node's rectangle is its **border box**. V1 has no borders and no margins, so:

```text
outer rect = content + padding
children are laid out inside the content box
gap is between children
min/max apply to the outer rect
grow/shrink/basis apply to the outer rect
```

`align` and `justify` apply to the content box. The root's outer rect is exactly
the viewport; root `min_*`/`max_*` are ignored so the host always knows the frame
size.

## Style derivation

The engine maps a node to a flexbox style. Kinds supply defaults; props override
them.

| Kind | Flex direction | Intrinsic size | Defaults |
| --- | --- | --- | --- |
| `container` | column | none | align stretch, justify start |
| `row` | row | none | align stretch, justify start |
| `column` | column | none | align stretch, justify start |
| `table` | column | none | align stretch, justify start |
| `tablist` | row | none | align stretch, justify start |
| `spacer` | — | 0 | grow 1, shrink 1, basis 0 |
| `text` | — | shaped text | shrink 0, basis auto |
| `heading` | — | shaped text (heading style) | shrink 0, basis auto |
| `button` | — | text + chrome padding, min size | shrink 0, no wrap |
| `textbox` | — | chrome minimum, one line | shrink 0, no wrap |

Overrides:

- `grow`, `shrink`, `basis`: any flex child.
- `padding`: containers only, in logical units.
- `gap`: containers only; horizontal and vertical gap are equal in V1.
- `align`: containers; cross-axis alignment of children.
- `justify`: `row`, `column`, `table`; main-axis distribution.
- `wrap`: text-bearing leaves (line wrap) and `row`/`column` (flex wrap).
- `min_*`/`max_*`: any node.

A prop that does not apply to the kind is rejected by [data.md](data.md#props)
before the engine runs.

`overflow` is host-owned. The engine lays out the full content and never clips;
`visible`, `clip` and `scroll` are applied by [host.md](host.md#scrolling). This
keeps the geometry independent of the scroll offset, which is what makes
`scroll_to` and focus preservation testable.

## Algorithm

1. Validate the tree and the viewport.
2. Build a taffy tree bottom-up. Nodes are pre-order, so children are built
   before their parent.
3. For each leaf, install a measure function:
   - `text`/`heading`: available width → line count × line height; min-content →
     widest unbreakable segment; max-content → widest paragraph.
   - `button`: available width is ignored; intrinsic text size + chrome padding,
     clamped to the chrome minimum.
   - `textbox`: chrome minimum; height is one line plus chrome padding.
   - `spacer`: zero.
4. Compute the root at the viewport. Taffy resolves grow, shrink, basis, gap,
   padding, alignment and wrapping.
5. Walk the tree in pre-order, adding the parent origin to each local position.
   Store one absolute `Rect` per node.
6. For each text-bearing node, break the text at the final content width and emit
   `TextLine`s. Set `overflow` if a line is wider than the content or the lines
   are taller than the rect.

Text-bearing nodes are `text`, `heading`, `button`, `textbox` and the `text`
cells inside a table row. A `button` is a leaf with no children; its label is its
`text`.

## Text breaking

The engine, not the host, decides line breaks:

- Split content on `\n` into paragraphs. A hard break is always a line break,
  even when `wrap = false`.
- Shape each paragraph with `Metrics::shape`.
- Obtain break opportunities from Unicode UAX #14 at grapheme boundaries
  (`unicode-linebreak`).
- Greedily fill lines up to the content width. If no opportunity fits, break at
  the last cluster that fits; a single cluster wider than the line is emitted
  alone and marked as overflow.
- With `wrap = false`, each paragraph is one line, regardless of width.
- `button` labels never wrap in V1; `textbox` is one line and the host scrolls
  it horizontally.
- Lines are left-aligned in V1; there is no text alignment prop.

Output:

```rust
pub struct Layout {
    pub viewport: Size,
    pub rects: Vec<Rect>,           // one per node, indexed by NodeId
    pub text: Vec<TextBlock>,
}

pub struct Rect { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

pub struct TextBlock {
    pub node: NodeId,
    pub lines: Vec<TextLine>,
    pub overflow: bool,
}

pub struct TextLine {
    pub byte_start: u32,            // in the node's full text
    pub byte_end: u32,
    pub rect: Rect,                 // line box, absolute
    pub baseline: f32,              // absolute y
}
```

The host paints exactly these glyph ranges at these boxes. Re-breaking in the
host is a conformance failure: it is how two platforms start disagreeing.

## Snapping

The engine returns logical geometry. Each host snaps it to its medium. Snapping
is part of the contract, not a rendering detail.

### Pixel hosts

```text
x0 = round(x * scale)       y0 = round(y * scale)
x1 = round((x + w) * scale) y1 = round((y + h) * scale)
w  = max(0, x1 - x0)        h  = max(0, y1 - y0)
```

- Snap edges, not sizes, so adjacent boxes share a pixel boundary.
- The result is integer physical pixels.
- Text line boxes snap the same way; the baseline is rounded.
- Interactive targets have no special minimum in the engine; a zero-size target
  is a layout bug the conformance suite reports. The terminal host grows the
  snapped rect to one cell.

### Terminal

```text
cx = floor(x / cell.width)        cy = floor(y / cell.height)
cx1 = ceil((x + w) / cell.width)  cy1 = ceil((y + h) / cell.height)
w = max(0, cx1 - cx)              h = max(0, cy1 - cy)
```

- Origin floors, far edge ceils: a box never disappears between cells.
- `button`, `textbox`, `tab` and any enabled focusable node with an action
  grow to at least `1 × 1` cell.
- Padding and gap snap with `round(value / cell)` (half up), minimum zero.
- A text line starts at `floor` and ends at `ceil`; if it is wider than the node,
  the host truncates at a cluster boundary and appends an ellipsis (`…`) when
  there is room.
- Borders do not exist in V1. A future border consumes a host-supplied border
  metric before geometry can stay shared.

### Output

A host's snapped layout is:

```rust
pub struct SnappedLayout {
    pub medium: Medium,             // Pixels | Cells
    pub rects: Vec<SnappedRect>,    // i32 x, y, w, h
    pub text: Vec<SnappedTextBlock>,
}
```

The logical `Layout` is retained for the inspector, tests and parity. The host
renders the snapped layout.

## Parity

Parity is structural, not photographic.

| Property | Requirement |
| --- | --- |
| Order and containment | same parent/child relationships and visual order |
| Proportions | grow factors resolve to the same ratios within one cell |
| Alignment | same start/center/end/space behavior |
| Breakpoints | same UAX #14 decisions for the same cluster advances |
| Snapped layout | exact per host after snapping |

Tests:

- the same tree and a fixed monospace `Metrics` produce the same logical rects
  in pixel and cell profiles, within `0.01` logical units;
- the same tree produces exact snapped rects for each profile;
- terminal snapshots compare cells after truncation; pixel hosts compare
  rectangles, not screenshots;
- a difference is a failing test, not a screenshot review.

Cross-platform `f32` differences are bounded by the epsilon. Text advances that
differ between fonts are a metric difference, not a layout bug; the parity suite
pins metrics so it tests the engine, and host goldens test the host.

## Determinism

- Taffy `0.16.1`, `unicode-linebreak` `0.1.5`, `unicode-segmentation` `1.14` and
  `unicode-width` `0.2` are pinned in `Cargo.lock`. A change is a new engine
  version in the host profile.
- The engine never iterates a hash map to produce output; children are ordered.
- The same inputs produce the same logical layout on every run.
- A host that pins different versions MUST pass the same golden suite or declare
  itself incompatible.

## Performance

- Build is linear in nodes; layout is linear on average.
- Text shaping is cached per `(kind, text)` within one layout pass; the same
  glyph run is not shaped twice.
- A host that already validated with its own limits calls `compute_validated`
  instead of `compute`; validation is never skipped, only done once.
- If the tree is unchanged and the viewport and metrics are unchanged, a host
  may reuse the previous `Layout` and rebuild only the per-frame bounds, text
  and paint commands. The trace still describes the committed frame.
- V1 recomputes the whole tree per update. Dirty-subtree recomputation and
  virtualization are later, additive work.
- Budget: a 4096-node tree and a 200×60 terminal frame in one frame budget
  (16 ms at 60 Hz). A host that cannot paint it in one pass is a bug.

## Conformance checklist

- [x] Golden geometry for: row split, gap, four-sided padding, spacer, grow
      ratios, shrink, basis, min/max, align, justify, flex wrap, text wrap,
      hard breaks, table rows, tablists.
- [x] Pixel and cell profiles for the same trees.
- [x] Text lines cover the full text without gaps or overlaps; byte ranges are
      UTF-8 boundaries and grapheme boundaries.
- [x] Overflow is reported, never silently clipped by the engine.
- [x] Every node has exactly one finite rect; a rect never has a negative size.
- [x] Terminal interactive targets are at least one cell.
- [x] Snapped pixel edges are integers and adjacent boxes share edges.
- [x] Two runs produce identical output.
- [ ] A different engine version fails the profile check.

The version check is still open: the engine and Unicode versions are pinned in
`Cargo.lock`, but a host does not yet refuse a layout produced by another engine
version.

## Open items

- The exact `f32` epsilon across architectures; `0.01` is the current proposal.
- Baseline derivation for terminals (font ascent vs a fixed fraction of cell
  height).
- Fractional `scale` on desktop and browser zoom.
- Bidi and complex scripts, deferred to Phase 8.
- Text alignment and tab stops, deferred.
- Borders and panels, which need a host-supplied border metric.
- Whether to expose visible ranges for virtualized tables, deferred to V1.1.
