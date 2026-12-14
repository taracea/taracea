# Reference: the Designer gist

A small C# layout system, reviewed as prior art for Taracea's type names. It is a
reference, not a dependency and not a template.

- Gist: <https://gist.github.com/janitochvvll2311/53dc2cd72e877c49077e0e94f39a1ad9>
- File: `Designer.cs` · 745 lines · dated 2026-06-27
- Model: an imperative layout tree. A parent computes a `Box` for each child;
  the app calls `Layout(Box)` and mutates rectangles.

## What it contains

| Type | Role |
| --- | --- |
| `AxisAlignment` | `Start`, `Center`, `End` for a child inside its parent |
| `Thickness` | four-sided `Left/Top/Right/Bottom` with operators and `Horizontal`/`Vertical` |
| `Box` | mutable rectangle: `Left`, `Top`, `Right`, `Bottom`, `Width`, `Height`, `Position`, `Size`; negative sizes rejected |
| `Block` | base element: `Box`, optional `Width`/`Height`, `Margin`, horizontal/vertical alignment, `Layout(Box)` |
| `FlowDirection` | `Forward`, `Backward` (reverse child order) |
| `ContentAlignment` | `Stretch`, `Start`, `Center`, `End`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly` |
| `RowLayout` / `ColumnLayout` | containers with `Padding`, `Direction`, `ContentAlignment`, children, `Layout(Box)` |

## Comparison with Taracea

| Designer gist | Taracea | Reading |
| --- | --- | --- |
| `Box` = rectangle | `Rect`/`Size` in layout | **Do not name a UI kind `box`**: `Box` is already geometry, and `std::boxed::Box` is a Rust type. |
| `Block` = base element | `Element` (builder) + `Node` (flat tree) | Different model: the gist is imperative and mutable; Taracea is declarative data interpreted by the host. Do not adopt `Block` as the base type. |
| `RowLayout` / `ColumnLayout` | `row` / `column` kinds | The gist is explicit; Taracea is shorter. `row` also names a table row. Decide in TN.6. |
| `Thickness` | `Edges` | A candidate rename: `Thickness` is standard in XAML/WPF; `Edges` is CSS-ish. |
| `AxisAlignment` | `Align` | A candidate rename; the gist has no `Stretch`, Taracea does. |
| `ContentAlignment` | `Justify` | A candidate rename. The gist has `SpaceEvenly`; Taracea does not. |
| `FlowDirection` | none | A feature gap: reverse child order is not in V1. |
| `Layout(Box)` on every block | host-owned layout engine | Taracea deliberately removes geometry from the app; this is the main architectural difference. |

## What to borrow

- The four-sided spacing value (`Thickness`) is the right shape; Taracea already
  has it as `Edges`.
- The explicit split between a child's cross-axis alignment and the container's
  main-axis distribution.
- `SpaceEvenly` as a candidate for `Justify`; confirm that taffy and the terminal
  can honor it before adding.
- The non-negative size invariant.

## What not to copy

- `Box` as a container name. It is a rectangle in the gist and in common graphics
  code; a UI kind named `box` would be ambiguous.
- `Block` as the app-facing base type. It conflates an element with a mutable
  rectangle and encourages the app to compute geometry.
- `Layout(Box)` in the app. Geometry belongs to the host; that is the core bet of
  Taracea (ADR 0002).
- Imperative mutation of rectangles. The app returns a tree; it never mutates a
  box.

## Consequence for TN.4


The gist confirms the recommendation: keep `view` as the app method, rename the
neutral container kind to **`container`**, and do not use `box`. The gist's
`Box` is exactly the geometry concept we do not want to overload.

The gist names were adopted in TN.6b (2026-12-14): `Thickness`,
`AxisAlignment`, `ContentAlignment` and `SpaceEvenly`. Taracea keeps `row` /
`column` instead of `RowLayout` / `ColumnLayout`.
