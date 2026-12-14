//! Golden geometry for the shared engine.

use taracea_core::{Basis, CellMetrics, Element, Kind, Platform, Size, Thickness};
use taracea_layout::{
    EPSILON, Layout, LayoutRequest, Medium, Metrics, MonospaceMetrics, Rect, compute,
    compute_validated, snap_cells, snap_pixels,
};

fn metrics() -> MonospaceMetrics {
    MonospaceMetrics::new(CellMetrics::new(10.0, 20.0)).with_baseline(16.0)
}

fn run(tree: &taracea_core::Tree, width: f32, height: f32) -> Layout {
    compute(LayoutRequest {
        tree,
        viewport: Size::new(width, height),
        metrics: &metrics(),
    })
    .expect("layout")
}

#[test]
fn a_row_splits_grow_evenly() {
    let tree = Element::new(Kind::Row)
        .child(Element::new(Kind::Spacer))
        .child(Element::new(Kind::Spacer))
        .build();
    let layout = run(&tree, 100.0, 50.0);
    assert_eq!(
        layout.rects[0],
        Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0
        }
    );
    assert_eq!(layout.rects[1].width, 50.0);
    assert_eq!(layout.rects[2].x, 50.0);
    assert_eq!(layout.rects[2].width, 50.0);
}

#[test]
fn padding_and_gap_apply_to_the_content_box() {
    let tree = Element::new(Kind::Column)
        .padding(Thickness::uniform(10.0))
        .gap(5.0)
        .child(Element::new(Kind::Spacer))
        .child(Element::new(Kind::Spacer))
        .build();
    let layout = run(&tree, 100.0, 100.0);
    assert_eq!((layout.rects[1].x, layout.rects[1].y), (10.0, 10.0));
    assert_eq!(layout.rects[1].width, 80.0);
    assert_eq!(layout.rects[1].height, 37.5);
    assert_eq!((layout.rects[2].x, layout.rects[2].y), (10.0, 52.5));
}

#[test]
fn grow_factors_resolve_to_their_ratio() {
    let tree = Element::new(Kind::Row)
        .child(Element::new(Kind::Spacer).grow(1.0))
        .child(Element::new(Kind::Spacer).grow(2.0))
        .build();
    let layout = run(&tree, 90.0, 20.0);
    assert!((layout.rects[1].width - 30.0).abs() < EPSILON);
    assert!((layout.rects[2].width - 60.0).abs() < EPSILON);
}

#[test]
fn basis_and_min_max_bound_the_box() {
    let tree = Element::new(Kind::Row)
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .shrink(0.0)
                .basis(Basis::Units(40.0)),
        )
        .child(
            Element::new(Kind::Spacer)
                .grow(1.0)
                .min_width(10.0)
                .max_width(30.0),
        )
        .build();
    let layout = run(&tree, 100.0, 20.0);
    assert_eq!(layout.rects[1].width, 40.0);
    assert_eq!(layout.rects[2].width, 30.0);
}

#[test]
fn align_and_justify_place_children() {
    let tree = Element::new(Kind::Row)
        .justify(taracea_core::ContentAlignment::SpaceBetween)
        .align(taracea_core::AxisAlignment::Center)
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .basis(Basis::Units(20.0)),
        )
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .basis(Basis::Units(30.0)),
        )
        .build();
    let layout = run(&tree, 100.0, 40.0);
    assert_eq!(layout.rects[1].x, 0.0);
    assert_eq!(layout.rects[2].x, 70.0);
    assert_eq!(layout.rects[1].height, 0.0);
}

#[test]
fn a_column_wraps_flex_lines() {
    let tree = Element::new(Kind::Row)
        .wrap(true)
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .basis(Basis::Units(60.0))
                .min_height(10.0),
        )
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .basis(Basis::Units(60.0))
                .min_height(10.0),
        )
        .build();
    let layout = run(&tree, 100.0, 40.0);
    assert_eq!(layout.rects[1].y, 0.0);
    assert_eq!(layout.rects[2].y, 20.0);
}

#[test]
fn table_and_tablist_pick_their_axes() {
    let table = Element::new(Kind::Table)
        .child(
            Element::new(Kind::Row).role(taracea_core::Role::Row).child(
                Element::new(Kind::Text)
                    .role(taracea_core::Role::Cell)
                    .text("cell"),
            ),
        )
        .build();
    let layout = run(&table, 100.0, 100.0);
    assert_eq!(layout.rects[1].x, 0.0);
    assert_eq!(layout.rects[1].y, 0.0);
    assert_eq!(layout.rects[1].width, 100.0);

    let tabs = Element::new(Kind::TabList)
        .child(
            Element::new(Kind::Button)
                .role(taracea_core::Role::Tab)
                .selected(true)
                .text("a"),
        )
        .child(
            Element::new(Kind::Button)
                .role(taracea_core::Role::Tab)
                .text("b"),
        )
        .build();
    let layout = run(&tabs, 100.0, 20.0);
    assert_eq!(layout.rects[1].x, 0.0);
    assert!(layout.rects[2].x >= layout.rects[1].width);
}

#[test]
fn text_wraps_at_spaces_and_reports_lines() {
    let tree = Element::new(Kind::Column)
        .child(Element::new(Kind::Text).text("one two three").wrap(true))
        .build();
    let layout = run(&tree, 100.0, 100.0);
    let text = layout.text_block(taracea_core::NodeId(1)).unwrap();
    assert_eq!(text.lines.len(), 2);
    assert_eq!(text.lines[0].rect.width, 80.0);
    assert_eq!(text.lines[1].rect.width, 50.0);
    assert_eq!(text.lines[1].baseline, 36.0);
    assert!(!text.overflow);
}

#[test]
fn hard_breaks_and_empty_paragraphs_keep_their_lines() {
    let tree = Element::new(Kind::Column)
        .child(Element::new(Kind::Text).text("a\n\nb"))
        .build();
    let layout = run(&tree, 100.0, 100.0);
    let text = layout.text_block(taracea_core::NodeId(1)).unwrap();
    assert_eq!(text.lines.len(), 3);
    assert_eq!(text.lines[0].byte_start, 0);
    assert_eq!(text.lines[0].byte_end, 2);
    assert_eq!(text.lines[1].byte_start, 2);
    assert_eq!(text.lines[1].byte_end, 3);
    assert_eq!(text.lines[2].byte_start, 3);
    assert_eq!(text.lines[2].byte_end, 4);
}

#[test]
fn button_chrome_is_inside_the_box() {
    struct ChromeMetrics(MonospaceMetrics);
    impl Metrics for ChromeMetrics {
        fn shape(&self, kind: Kind, text: &str) -> taracea_layout::ShapedText {
            self.0.shape(kind, text)
        }
        fn chrome(&self, kind: Kind) -> taracea_layout::Chrome {
            if matches!(kind, Kind::Button | Kind::TextBox) {
                taracea_layout::Chrome {
                    padding: Thickness::symmetric(4.0, 2.0),
                    min_size: Size::new(30.0, 20.0),
                }
            } else {
                taracea_layout::Chrome::default()
            }
        }
    }

    let metrics = ChromeMetrics(metrics());
    let tree = Element::new(Kind::Column)
        .child(Element::new(Kind::Button).text("ok"))
        .child(Element::new(Kind::TextBox).value("value"))
        .build();
    let layout = compute(LayoutRequest {
        tree: &tree,
        viewport: Size::new(200.0, 100.0),
        metrics: &metrics,
    })
    .unwrap();

    // The button is stretched by the column, so only its height shows the chrome.
    assert_eq!(layout.rects[1].height, 24.0);
    let text = layout.text_block(taracea_core::NodeId(1)).unwrap();
    assert_eq!(text.lines[0].rect.x, 4.0);
    assert_eq!(layout.rects[2].height, 24.0);
}

#[test]
fn lines_cover_the_full_text_without_gaps() {
    let tree = Element::new(Kind::Column)
        .child(
            Element::new(Kind::Text)
                .text("alpha\nbeta gamma")
                .wrap(true),
        )
        .build();
    let layout = run(&tree, 60.0, 200.0);
    let text = layout.text_block(taracea_core::NodeId(1)).unwrap();
    let mut cursor = 0;
    for line in &text.lines {
        assert_eq!(line.byte_start, cursor);
        cursor = line.byte_end;
    }
    assert_eq!(cursor, "alpha\nbeta gamma".len() as u32);
}

#[test]
fn pixel_snapping_shares_edges() {
    let tree = Element::new(Kind::Row)
        .child(Element::new(Kind::Spacer))
        .child(Element::new(Kind::Spacer))
        .build();
    let layout = run(&tree, 101.0, 50.0);
    let snapped = snap_pixels(&layout, 2.0).unwrap();
    assert_eq!(snapped.medium, Medium::Pixels);
    assert_eq!(
        snapped.rects[1].x + snapped.rects[1].width,
        snapped.rects[2].x
    );
    assert_eq!(snapped.rects[0].x, 0);
    assert_eq!(snapped.rects[0].width, 202);
}

#[test]
fn cell_snapping_floors_origins_and_ceils_edges() {
    let tree = Element::new(Kind::Column)
        .padding(Thickness::uniform(2.0))
        .child(Element::new(Kind::Text).text("x"))
        .build();
    let layout = run(&tree, 100.0, 40.0);
    let snapped = snap_cells(&layout, &tree, CellMetrics::new(8.0, 16.0)).unwrap();
    assert_eq!(snapped.medium, Medium::Cells);
    assert_eq!(snapped.rects[0].width, 13);
    assert_eq!(snapped.rects[1].x, 0);
    assert_eq!(snapped.rects[1].width, 13);
    assert_eq!(snapped.text[0].lines[0].rect.width, 2);
}

#[test]
fn interactive_cells_never_vanish() {
    let tree = Element::new(Kind::Button).build();
    let layout = run(&tree, 0.0, 0.0);
    let snapped = snap_cells(&layout, &tree, CellMetrics::new(8.0, 16.0)).unwrap();
    assert_eq!(snapped.rects[0].width, 1);
    assert_eq!(snapped.rects[0].height, 1);
}

#[test]
fn shrink_fits_oversized_children() {
    let tree = Element::new(Kind::Row)
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .shrink(1.0)
                .basis(Basis::Units(80.0)),
        )
        .child(
            Element::new(Kind::Spacer)
                .grow(0.0)
                .shrink(1.0)
                .basis(Basis::Units(80.0)),
        )
        .build();
    let layout = run(&tree, 100.0, 20.0);
    assert!((layout.rects[1].width - 50.0).abs() < EPSILON);
    assert!((layout.rects[2].width - 50.0).abs() < EPSILON);
}

#[test]
fn overflow_is_reported_and_never_clipped_by_the_engine() {
    let tree = Element::new(Kind::Column)
        .child(Element::new(Kind::Text).text("unbreakable"))
        .build();
    let layout = run(&tree, 40.0, 20.0);
    let text = layout.text_block(taracea_core::NodeId(1)).unwrap();
    assert!(text.overflow);
    assert!(text.lines[0].rect.width > 40.0);
}

#[test]
fn every_node_has_a_finite_non_negative_rect() {
    let tree = Element::new(Kind::Column)
        .padding(Thickness::symmetric(3.0, 7.0))
        .gap(2.0)
        .child(
            Element::new(Kind::Row)
                .child(Element::new(Kind::Text).text("hello world").wrap(true))
                .child(Element::new(Kind::Button).text("ok")),
        )
        .build();
    let layout = run(&tree, 120.0, 80.0);
    assert_eq!(layout.rects.len(), tree.len());
    for rect in &layout.rects {
        assert!(rect.x.is_finite() && rect.y.is_finite());
        assert!(rect.width.is_finite() && rect.height.is_finite());
        assert!(rect.width >= 0.0 && rect.height >= 0.0);
    }
}

#[test]
fn layout_is_deterministic() {
    let tree = Element::new(Kind::Column)
        .padding(Thickness::uniform(3.0))
        .gap(2.0)
        .child(Element::new(Kind::Text).text("same").wrap(true))
        .child(Element::new(Kind::Button).text("go"))
        .build();
    let first = run(&tree, 120.0, 80.0);
    let second = run(&tree, 120.0, 80.0);
    assert_eq!(first, second);
}

#[test]
fn validated_and_checked_runs_agree() {
    let tree = Element::new(Kind::Column)
        .child(Element::new(Kind::Text).text("same").wrap(true))
        .build();
    let metrics = metrics();
    let request = || LayoutRequest {
        tree: &tree,
        viewport: Size::new(100.0, 50.0),
        metrics: &metrics,
    };
    assert_eq!(
        compute(request()).unwrap(),
        compute_validated(request()).unwrap()
    );
}

#[test]
fn rejects_an_invalid_viewport() {
    let tree = Element::new(Kind::Text).text("x").build();
    let error = compute(LayoutRequest {
        tree: &tree,
        viewport: Size::new(f32::NAN, 10.0),
        metrics: &metrics(),
    })
    .unwrap_err();
    assert!(matches!(
        error,
        taracea_layout::LayoutError::Viewport { .. }
    ));
}

#[test]
fn rejects_an_invalid_tree() {
    let tree = Element::new(Kind::Text)
        .child(Element::new(Kind::Text))
        .build();
    let error = compute(LayoutRequest {
        tree: &tree,
        viewport: Size::new(10.0, 10.0),
        metrics: &metrics(),
    })
    .unwrap_err();
    assert!(matches!(error, taracea_layout::LayoutError::Tree(_)));
}

#[test]
fn the_context_platform_does_not_change_geometry() {
    let first = taracea_core::Context::new(Platform::Headless, Size::new(80.0, 24.0));
    let second = taracea_core::Context::new(Platform::Tui, Size::new(80.0, 24.0));
    assert_eq!(first.viewport, second.viewport);
}
