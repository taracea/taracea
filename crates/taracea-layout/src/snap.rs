//! Per-media snapping of logical geometry.
//!
//! The engine returns logical units. A host snaps edges to physical pixels or
//! terminal cells. Snapping is part of the contract because two hosts must not
//! disagree about a boundary.

use taracea_core::{CellMetrics, Role, Tree};

use crate::{Layout, LayoutError, Rect, TextLine};

/// The medium a snapped layout targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    /// Physical pixels.
    Pixels,
    /// Terminal cells.
    Cells,
}

/// A snapped rectangle: integer physical pixels or cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SnappedRect {
    /// Horizontal origin.
    pub x: i32,
    /// Vertical origin.
    pub y: i32,
    /// Width; never negative.
    pub width: i32,
    /// Height; never negative.
    pub height: i32,
}

/// A snapped line box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnappedTextLine {
    /// Byte offset in the node's text.
    pub byte_start: u32,
    /// Byte offset after the line.
    pub byte_end: u32,
    /// Snapped line box.
    pub rect: SnappedRect,
    /// Snapped baseline row or pixel.
    pub baseline: i32,
}

/// A snapped text block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnappedTextBlock {
    /// The node the block belongs to.
    pub node: taracea_core::NodeId,
    /// Snapped line boxes.
    pub lines: Vec<SnappedTextLine>,
    /// A line is wider than the box or the text is taller than the box.
    pub overflow: bool,
}

/// A complete snapped layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnappedLayout {
    /// The target medium.
    pub medium: Medium,
    /// One rectangle per node, indexed by [`taracea_core::NodeId`].
    pub rects: Vec<SnappedRect>,
    /// Snapped text blocks in pre-order.
    pub text: Vec<SnappedTextBlock>,
}

/// Snaps a logical layout to physical pixels at `scale`.
///
/// # Errors
///
/// Returns [`LayoutError::Scale`] when `scale` is not a positive finite number.
pub fn snap_pixels(layout: &Layout, scale: f32) -> Result<SnappedLayout, LayoutError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(LayoutError::Scale(scale));
    }

    let rects = layout
        .rects
        .iter()
        .map(|rect| {
            let x0 = (rect.x * scale).round() as i32;
            let y0 = (rect.y * scale).round() as i32;
            let x1 = ((rect.x + rect.width) * scale).round() as i32;
            let y1 = ((rect.y + rect.height) * scale).round() as i32;
            SnappedRect {
                x: x0,
                y: y0,
                width: (x1 - x0).max(0),
                height: (y1 - y0).max(0),
            }
        })
        .collect();

    let text = layout
        .text
        .iter()
        .map(|block| SnappedTextBlock {
            node: block.node,
            lines: block
                .lines
                .iter()
                .map(|line| snap_pixel_line(line, scale))
                .collect(),
            overflow: block.overflow,
        })
        .collect();

    Ok(SnappedLayout {
        medium: Medium::Pixels,
        rects,
        text,
    })
}

fn snap_pixel_line(line: &TextLine, scale: f32) -> SnappedTextLine {
    let rect = line.rect;
    let x0 = (rect.x * scale).round() as i32;
    let y0 = (rect.y * scale).round() as i32;
    let x1 = ((rect.x + rect.width) * scale).round() as i32;
    let y1 = ((rect.y + rect.height) * scale).round() as i32;
    SnappedTextLine {
        byte_start: line.byte_start,
        byte_end: line.byte_end,
        rect: SnappedRect {
            x: x0,
            y: y0,
            width: (x1 - x0).max(0),
            height: (y1 - y0).max(0),
        },
        baseline: (line.baseline * scale).round() as i32,
    }
}

/// Snaps a logical layout to terminal cells.
///
/// Origins floor and far edges ceil, so a box never disappears between cells.
/// Interactive targets grow to at least one cell.
///
/// # Errors
///
/// Returns [`LayoutError::Cell`] when a cell dimension is not a positive finite
/// number, and [`LayoutError::Metrics`] when the tree and the layout disagree.
pub fn snap_cells(
    layout: &Layout,
    tree: &Tree,
    cell: CellMetrics,
) -> Result<SnappedLayout, LayoutError> {
    if !cell.width.is_finite()
        || cell.width <= 0.0
        || !cell.height.is_finite()
        || cell.height <= 0.0
    {
        return Err(LayoutError::Cell {
            width: cell.width,
            height: cell.height,
        });
    }
    if tree.len() != layout.rects.len() {
        return Err(LayoutError::Metrics(
            "the layout and the tree have different node counts".to_owned(),
        ));
    }

    let rects = layout
        .rects
        .iter()
        .zip(&tree.nodes)
        .map(|(rect, node)| {
            let mut snapped = snap_cell_rect(rect, cell);
            if interactive(node) {
                snapped.width = snapped.width.max(1);
                snapped.height = snapped.height.max(1);
            }
            snapped
        })
        .collect();

    let text = layout
        .text
        .iter()
        .map(|block| SnappedTextBlock {
            node: block.node,
            lines: block
                .lines
                .iter()
                .map(|line| snap_cell_line(line, cell))
                .collect(),
            overflow: block.overflow,
        })
        .collect();

    Ok(SnappedLayout {
        medium: Medium::Cells,
        rects,
        text,
    })
}

fn snap_cell_rect(rect: &Rect, cell: CellMetrics) -> SnappedRect {
    let x0 = (rect.x / cell.width).floor() as i32;
    let y0 = (rect.y / cell.height).floor() as i32;
    let x1 = ((rect.x + rect.width) / cell.width).ceil() as i32;
    let y1 = ((rect.y + rect.height) / cell.height).ceil() as i32;
    SnappedRect {
        x: x0,
        y: y0,
        width: (x1 - x0).max(0),
        height: (y1 - y0).max(0),
    }
}

fn snap_cell_line(line: &TextLine, cell: CellMetrics) -> SnappedTextLine {
    SnappedTextLine {
        byte_start: line.byte_start,
        byte_end: line.byte_end,
        rect: snap_cell_rect(&line.rect, cell),
        baseline: (line.baseline / cell.height).round() as i32,
    }
}

fn interactive(node: &taracea_core::Node) -> bool {
    let props = &node.props;
    let focusable_with_action = props.focusable && props.action.is_some() && !props.disabled;
    focusable_with_action
        || matches!(
            node.kind,
            taracea_core::Kind::Button | taracea_core::Kind::TextBox
        )
        || node.role == Role::Tab
}
