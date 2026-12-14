//! Host-owned vertical scrolling and clipping.
//!
//! A node with `overflow = scroll` is a scroll container. Its direct content
//! moves by a cell offset while the container box stays put. Every descendant is
//! clipped to the container rectangle; nested containers compose.
//!
//! This slice scrolls vertically. Horizontal offsets are represented in the
//! trace but stay zero until a view needs them.

use taracea_core::prelude::*;
use taracea_layout::SnappedLayout;

use crate::focus::{self, FocusAnchor};

/// A persisted scroll offset for one container.
#[derive(Clone, Debug)]
pub struct ScrollWindow {
    /// Identity of the scroll container.
    pub anchor: FocusAnchor,
    /// Horizontal offset in the snapped unit of the host: cells or pixels.
    pub x: i32,
    /// Vertical offset in the snapped unit of the host: cells or pixels.
    pub y: i32,
}

/// A cell or pixel rectangle used as a clip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clip {
    /// Left edge, inclusive.
    pub x0: i32,
    /// Top edge, inclusive.
    pub y0: i32,
    /// Right edge, exclusive.
    pub x1: i32,
    /// Bottom edge, exclusive.
    pub y1: i32,
}

impl Clip {
    fn screen(width: usize, height: usize) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: i32::try_from(width).unwrap_or(i32::MAX),
            y1: i32::try_from(height).unwrap_or(i32::MAX),
        }
    }

    fn from_rect(rect: Rect, offset_x: i32, offset_y: i32) -> Self {
        let x0 = rect.x - offset_x;
        let y0 = rect.y - offset_y;
        Self {
            x0,
            y0,
            x1: x0 + rect.width,
            y1: y0 + rect.height,
        }
    }

    fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    /// Whether a row of the snapped unit lies inside the clip.
    pub fn contains_row(self, y: i32) -> bool {
        y >= self.y0 && y < self.y1
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Rect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl From<taracea_layout::SnappedRect> for Rect {
    fn from(rect: taracea_layout::SnappedRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// Per-node offsets and clips for one frame.
#[derive(Clone, Debug)]
pub struct ScrollView {
    offsets_x: Vec<i32>,
    offsets: Vec<i32>,
    clips: Vec<Option<Clip>>,
}

impl ScrollView {
    /// Builds the frame view from the committed windows.
    pub fn build(
        tree: &Tree,
        snapped: &SnappedLayout,
        windows: &[ScrollWindow],
        width: usize,
        height: usize,
    ) -> Self {
        let parents = focus::parents(tree);
        let mut offsets = vec![0; tree.len()];
        let mut offsets_x = vec![0; tree.len()];
        let mut clips: Vec<Option<Clip>> = vec![None; tree.len()];
        let screen = Clip::screen(width, height);
        let mut window_y = vec![0; tree.len()];
        let mut window_x = vec![0; tree.len()];
        for window in windows {
            if let Some(id) = focus::resolve(tree, &window.anchor) {
                window_y[id.index()] = window.y;
                window_x[id.index()] = window.x;
            }
        }

        for node in &tree.nodes {
            let index = node.id.index();
            let (base, base_x, inherited) = match parents[index] {
                Some((parent, _)) => {
                    let parent_node = tree.node(parent).expect("parent exists");
                    let extra = if is_scroll(parent_node) {
                        window_y[parent.index()]
                    } else {
                        0
                    };
                    let extra_x = if is_scroll(parent_node) {
                        window_x[parent.index()]
                    } else {
                        0
                    };
                    (
                        offsets[parent.index()] + extra,
                        offsets_x[parent.index()] + extra_x,
                        clips[parent.index()],
                    )
                }
                None => (0, 0, Some(screen)),
            };
            offsets[index] = base;
            offsets_x[index] = base_x;
            let clip = match parents[index] {
                Some((parent, _)) if is_clip(tree.node(parent).expect("parent exists")) => {
                    let rect = Rect::from(snapped.rects[parent.index()]);
                    let rect =
                        Clip::from_rect(rect, offsets_x[parent.index()], offsets[parent.index()]);
                    Some(rect.intersect(inherited.unwrap_or(screen)))
                }
                _ => inherited,
            };
            clips[index] = clip;
        }

        Self {
            offsets_x,
            offsets,
            clips,
        }
    }

    /// The vertical offset applied to a node's content.
    pub fn offset(&self, id: NodeId) -> i32 {
        self.offsets.get(id.index()).copied().unwrap_or(0)
    }

    /// The horizontal offset applied to a node's content.
    pub fn offset_x(&self, id: NodeId) -> i32 {
        self.offsets_x.get(id.index()).copied().unwrap_or(0)
    }

    /// The clip inherited from ancestors, if any.
    pub fn clip(&self, id: NodeId) -> Option<Clip> {
        self.clips.get(id.index()).copied().flatten()
    }
}

/// Whether a node is a scroll container.
pub fn is_scroll(node: &Node) -> bool {
    node.props.overflow == Overflow::Scroll
}

/// Whether a node clips its content.
pub fn is_clip(node: &Node) -> bool {
    node.props.overflow != Overflow::Visible
}

/// The maximum vertical offset for a container, in cells.
pub fn max_offset(tree: &Tree, snapped: &SnappedLayout, id: NodeId) -> i32 {
    let Some(node) = tree.node(id) else {
        return 0;
    };
    let Some(container) = snapped.rects.get(id.index()) else {
        return 0;
    };
    let bottom = container.y + container.height;
    let mut content = bottom;
    for child in &node.children {
        if let Some(rect) = snapped.rects.get(child.index()) {
            content = content.max(rect.y + rect.height);
        }
    }
    (content - bottom).max(0)
}

/// The maximum horizontal offset for a container, in cells or pixels.
///
/// The extent walks descendants because a row usually takes the container's
/// width while its cells hold the wide content. Nested scroll containers are
/// counted as boxes but not descended into.
pub fn max_offset_x(tree: &Tree, snapped: &SnappedLayout, id: NodeId) -> i32 {
    let Some(node) = tree.node(id) else {
        return 0;
    };
    let Some(container) = snapped.rects.get(id.index()) else {
        return 0;
    };
    let right = container.x + container.width;
    let mut content = right;
    let mut stack: Vec<NodeId> = node.children.iter().rev().copied().collect();
    while let Some(current) = stack.pop() {
        let Some(descendant) = tree.node(current) else {
            continue;
        };
        if let Some(rect) = snapped.rects.get(current.index()) {
            content = content.max(rect.x + rect.width);
        }
        if is_scroll(descendant) {
            continue;
        }
        stack.extend(descendant.children.iter().rev().copied());
    }
    (content - right).max(0)
}

/// Finds the nearest scroll container above a node.
pub fn nearest(tree: &Tree, parents: &[Option<(NodeId, usize)>], id: NodeId) -> Option<NodeId> {
    let mut current = id;
    loop {
        let (parent, _) = parents.get(current.index()).copied().flatten()?;
        let node = tree.node(parent)?;
        if is_scroll(node) {
            return Some(parent);
        }
        current = parent;
    }
}

/// The persisted offset of a container, if any.
pub fn window_y(tree: &Tree, windows: &[ScrollWindow], id: NodeId) -> Option<i32> {
    windows
        .iter()
        .find(|window| focus::resolve(tree, &window.anchor) == Some(id))
        .map(|window| window.y)
}

/// The persisted horizontal offset of a container, if any.
pub fn window_x(tree: &Tree, windows: &[ScrollWindow], id: NodeId) -> Option<i32> {
    windows
        .iter()
        .find(|window| focus::resolve(tree, &window.anchor) == Some(id))
        .map(|window| window.x)
}

/// Moves a container by `(dx, dy)`, clamped to its content.
///
/// Returns the container and the committed offsets when either changed.
pub fn scroll_by(
    tree: &Tree,
    snapped: &SnappedLayout,
    windows: &mut [ScrollWindow],
    id: NodeId,
    dx: i32,
    dy: i32,
) -> Option<(NodeId, i32, i32)> {
    let index = windows
        .iter()
        .position(|window| focus::resolve(tree, &window.anchor) == Some(id))?;
    let max_x = max_offset_x(tree, snapped, id);
    let max_y = max_offset(tree, snapped, id);
    let next_x = (windows[index].x + dx).clamp(0, max_x);
    let next_y = (windows[index].y + dy).clamp(0, max_y);
    if next_x == windows[index].x && next_y == windows[index].y {
        return None;
    }
    windows[index].x = next_x;
    windows[index].y = next_y;
    Some((id, next_x, next_y))
}

fn set_window_y(tree: &Tree, windows: &mut [ScrollWindow], id: NodeId, y: i32) -> Option<i32> {
    let index = windows
        .iter()
        .position(|window| focus::resolve(tree, &window.anchor) == Some(id))?;
    let previous = windows[index].y;
    windows[index].y = y;
    Some(previous)
}

/// Rebuilds the window list for a new tree and clamps every offset.
///
/// Returns the containers whose offset changed.
pub fn reconcile(
    tree: &Tree,
    snapped: &SnappedLayout,
    windows: &mut Vec<ScrollWindow>,
) -> Vec<(NodeId, i32, i32)> {
    let parents = focus::parents(tree);
    let previous = std::mem::take(windows);
    let mut next = Vec::new();
    let mut changes = Vec::new();
    for node in &tree.nodes {
        if !is_scroll(node) {
            continue;
        }
        let Some(anchor) = focus::anchor(tree, &parents, node.id) else {
            continue;
        };
        let old = previous
            .iter()
            .find(|window| window.anchor == anchor)
            .map_or((0, 0), |window| (window.x, window.y));
        let x = old.0.clamp(0, max_offset_x(tree, snapped, node.id));
        let y = old.1.clamp(0, max_offset(tree, snapped, node.id));
        if old != (x, y) {
            changes.push((node.id, x, y));
        }
        next.push(ScrollWindow { anchor, x, y });
    }
    *windows = next;
    changes
}

/// Reveals a node in its nearest scroll container.
///
/// Returns the changed container and its new offset.
pub fn reveal(
    tree: &Tree,
    snapped: &SnappedLayout,
    windows: &mut [ScrollWindow],
    node: NodeId,
    align: ScrollAlign,
) -> Option<(NodeId, i32, i32)> {
    let parents = focus::parents(tree);
    let container = nearest(tree, &parents, node)?;
    let max = max_offset(tree, snapped, container);
    let current = window_y(tree, windows, container).unwrap_or(0);
    let x = window_x(tree, windows, container).unwrap_or(0);
    let target = target_offset(snapped, node, container, align, current, max);
    if target == current {
        return None;
    }
    set_window_y(tree, windows, container, target)?;
    Some((container, x, target))
}

fn target_offset(
    snapped: &SnappedLayout,
    node: NodeId,
    container: NodeId,
    align: ScrollAlign,
    current: i32,
    max: i32,
) -> i32 {
    let Some(node_rect) = snapped.rects.get(node.index()) else {
        return current;
    };
    let Some(container_rect) = snapped.rects.get(container.index()) else {
        return current;
    };
    let top = node_rect.y - current;
    let bottom = top + node_rect.height;
    let view_top = container_rect.y;
    let view_bottom = view_top + container_rect.height;
    let delta = match align {
        ScrollAlign::Start => top - view_top,
        ScrollAlign::End => bottom - view_bottom,
        ScrollAlign::Center => ((top + bottom) - (view_top + view_bottom)) / 2,
        ScrollAlign::Nearest if top < view_top => top - view_top,
        ScrollAlign::Nearest if bottom > view_bottom => bottom - view_bottom,
        ScrollAlign::Nearest => 0,
    };
    (current + delta).clamp(0, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scrolled_tree() -> Tree {
        let rows = (0..10).map(|index| {
            Element::new(Kind::Row).key(index + 10).child(
                Element::new(Kind::Text)
                    .role(Role::Cell)
                    .text(format!("row {index}")),
            )
        });
        Element::new(Kind::Column)
            .child(
                Element::new(Kind::Table)
                    .key(1)
                    .grow(1.0)
                    .min_height(0.0)
                    .children(rows),
            )
            .build()
    }

    fn snapped(tree: &Tree) -> taracea_layout::SnappedLayout {
        let layout = taracea_layout::compute(taracea_layout::LayoutRequest {
            tree,
            viewport: Size::new(80.0, 40.0),
            metrics: &taracea_layout::MonospaceMetrics::default(),
        })
        .unwrap();
        taracea_layout::snap_cells(&layout, tree, CellMetrics::new(8.0, 16.0)).unwrap()
    }

    #[test]
    fn clips_children_to_the_container() {
        let tree = scrolled_tree();
        let snapped = snapped(&tree);
        let view = ScrollView::build(&tree, &snapped, &[], 10, 5);
        let row = tree.nodes[2].id;
        let clip = view.clip(row).unwrap();
        let table = tree.nodes[1].id;
        assert_eq!(clip.y0, snapped.rects[table.index()].y);
        assert!(clip.y1 <= 5);
    }

    #[test]
    fn reveal_and_clamp() {
        let tree = scrolled_tree();
        let snapped = snapped(&tree);
        let parents = focus::parents(&tree);
        let table = tree.nodes[1].id;
        let anchor = focus::anchor(&tree, &parents, table).unwrap();
        let max = max_offset(&tree, &snapped, table);
        assert!(max > 0, "table rect {:?}", snapped.rects[table.index()]);
        let mut windows = vec![ScrollWindow { anchor, x: 0, y: 0 }];
        let last = tree.nodes.last().unwrap().id;
        let change = reveal(&tree, &snapped, &mut windows, last, ScrollAlign::Nearest);
        let (id, x, y) = change.expect("scrolled");
        assert_eq!(id, table);
        assert_eq!(x, 0);
        assert!(y > 0);
        assert!(y <= max);
    }
}
