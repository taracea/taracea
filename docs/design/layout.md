# Layout

> Normative interface: [`docs/contracts/layout.md`](../contracts/layout.md).

The layout engine is the reason three hosts can share one interface. It lives in
`taracea-layout`, runs in the host, and is the only implementation of geometry.

## One engine, host metrics

The engine is built on [taffy](https://github.com/DioxusLabs/taffy) and compiled
natively for the terminal and desktop hosts and to WebAssembly for the browser
host. It is never linked into the untrusted app.

```
tree ──► taracea-layout (taffy) ──► rectangles ──► host snap ──► media
                 ▲
          metrics from the host
```

The app cannot measure text or query geometry. The host exposes one synchronous
metric to the engine: advance width, line height, ascent and descent for a run of
text in the active font. The engine decides line breaks with those metrics; the
host does shaping, because shaping is where platforms actually differ.

## Units

- Everything the app writes is in **logical units** (device-independent pixels).
- The host reports `scale` in `context`; a retina display at 2× renders the same
  boxes at twice the pixels.
- A terminal reports cell metrics: `cell_width`, `cell_height`, columns and rows.
  The engine still computes logical units; the terminal host divides by the cell
  size at the end.
- Sizes are hints, not promises. An app that needs an exact size is a design bug.

## The portable subset

The engine implements only what all three media can express:

| Concept | Supported |
| --- | --- |
| direction | row, column |
| gap | yes |
| padding / margin | yes (margin in V1.1) |
| grow / shrink | yes |
| basis | yes |
| min / max size | yes |
| align / justify | yes |
| wrap | yes, where the primitive allows it |
| overflow | scroll / clip (host-owned scrolling) |
| absolute positioning | no |
| z-index | no |
| CSS selectors, calc, transforms | no |

## Snapping

The host snaps the computed rectangles. The rules are part of the contract.

| Concept | Pixels (web, desktop) | Cells (terminal) |
| --- | --- | --- |
| Unit | logical unit × scale | one cell |
| Origin | subpixel | `floor` |
| Size | exact | `ceil`, minimum one cell for interactive targets |
| Gap / padding | exact | rounded to cells; zero is allowed |
| Text that does not fit | ellipsis or wrap | ellipsis, wrap only where the primitive allows |
| Borders | 1 physical pixel | one cell per side |
| Image | rendered | placeholder + alt text |
| Animation | interpolated | snapped per host frame |

A terminal host that cannot honor a rule must report a degraded host feature, not
silently clip.

## Parity

Parity is structural, not photographic:

- **Order and containment**: the same parent/child relationships and the same
  visual order.
- **Proportions**: grow factors resolve to the same ratios within one cell.
- **Alignment**: the same start/center/end behavior.
- **Breakpoints**: the same wrap points, modulo the metric differences the host
  reports.

Each host has golden geometry for the same scripted trees. Pixel hosts compare
exact rectangles; the terminal compares cell rectangles with zero tolerance after
snapping. A difference is a failing test, not a screenshot review.

## Text

Text is the only part of layout that cannot be fully shared:

- **Web / desktop**: the browser shapes and renders text. The engine gets
  metrics from `canvas.measureText` or the equivalent and breaks lines.
- **Terminal**: monospace cells, `unicode-width` for CJK and emoji. No shaping,
  no ligatures, no proportional fonts.
- **Native desktop (later)**: `parley` for shaping, `skrifa` for fonts.

Where the media cannot agree, the difference is documented as a host feature. The
app should not depend on exact text width.

## What the app cannot do

- Query a measured rectangle. This forces a round trip and leaks the platform.
- Position a child absolutely.
- Choose a font, a color or a pixel size.
- Ask for a specific cell count.

If a real need appears, it becomes an explicit host feature with a measured cost,
not an escape hatch in the builder.

## Why not CSS

Letting the browser do layout is cheaper for web and fatal for parity: CSS has no
deterministic equivalent in a terminal, and the same tree would produce different
geometry per host. Taracea's bet is that systems tools need the same dense,
predictable layout in a terminal and in a panel, so the engine must be shared.

The cost is real: in the web host the DOM becomes a positioned mirror, text
selection and IME need a hidden input, and accessibility is carried by ARIA
rather than native text flow. If a future target needs native CSS, it is a
separate provider behind the same builder, with its own parity tests — not a
silent fork.

## Versioning and performance

- The engine version is part of the host profile. A host that pins a different
  engine must pass the same golden suite or declare itself incompatible.
- Layout is computed per frame; only dirty subtrees trigger a recompute (V1.1).
- The terminal host budgets a frame in cells, not pixels: a 200×60 screen is
  cheap, and a host that cannot paint it in one frame is a bug.

## Optimization ladder

The full snapshot plus linear passes is the contract, not a temporary shortcut.
Optimize inside the passes before adding API or modes.

Implemented:

- one validation per host: `compute_validated` after `validate_with`;
- layout reuse when the tree, viewport and metrics are unchanged;
- a pre-order parent map on mount and trace-buffer reuse in the headless host.

Measure before adding any of these:

- cache the previous identity map between frames (the diff currently rebuilds
  both sides);
- cache `break_ranges` per `(kind, text, width)` within a pass;
- reuse layout and trace buffer capacities in every host, not just headless.

Additive later, each with a bench as its trigger:

- a persistent taffy tree with dirty subtrees, when layout dominates the frame;
- virtualized tables with `visible_range`, when a view needs more rows than the
  node budget;
- `App::view_tree` to write a tree directly, when guest snapshot construction
  dominates;
- a cross-frame shaping cache in the host, when shaping dominates.

Rejected as over-engineering for this mechanism:

- app-supplied patches or a retained component tree: two sources of diff and
  local state the host cannot validate;
- a byte codec for speed: a second schema and a second decoder;
- public "fast mode" flags that skip validation or change semantics; if a mode
  changes what is rendered (virtualization), it is a feature with its own
  conformance tests, not a performance switch.

Do not add an opt-in to the ABI. Additive API only when it changes semantics.
