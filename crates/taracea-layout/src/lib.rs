//! Shared flex layout for every Taracea host.
//!
//! One implementation computes geometry for all three media. The host supplies
//! text metrics and snaps the result: pixels in a window or a browser, cells in a
//! terminal. Because the engine is shared, two hosts never disagree about order,
//! proportions or wrapping — only about resolution.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

use std::fmt;

use taffy::prelude::length;
use taffy::{
    AvailableSpace, FlexDirection, Layout as TaffyLayout, NodeId as TaffyNodeId, Size as TaffySize,
    Style, TaffyTree,
};
use taracea_core::{Kind, Node, NodeId, Tree, TreeError};

/// A measured size in logical units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSize {
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// Text measurement supplied by the host.
///
/// The engine owns line breaking; the host owns shaping and font metrics.
pub trait Metrics {
    /// Measures a run of text for a primitive.
    fn measure(&self, kind: Kind, text: &str) -> TextSize;
}

/// A deterministic monospace metric, useful for tests and terminals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonospaceMetrics {
    /// Advance width of one cell.
    pub char_width: f32,
    /// Line height of one cell.
    pub line_height: f32,
}

impl Default for MonospaceMetrics {
    fn default() -> Self {
        Self {
            char_width: 8.0,
            line_height: 16.0,
        }
    }
}

impl Metrics for MonospaceMetrics {
    fn measure(&self, _kind: Kind, text: &str) -> TextSize {
        TextSize {
            width: text.chars().count() as f32 * self.char_width,
            height: self.line_height,
        }
    }
}

/// A rectangle in logical units, relative to the viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Horizontal origin.
    pub x: f32,
    /// Vertical origin.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// Computed geometry for a whole tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Viewport width used for the computation.
    pub width: f32,
    /// Viewport height used for the computation.
    pub height: f32,
    /// One rectangle per node, indexed by [`NodeId`].
    pub rects: Vec<Rect>,
}

impl Layout {
    /// Returns the rectangle of a node.
    #[must_use]
    pub fn rect(&self, id: NodeId) -> Option<Rect> {
        self.rects.get(id.index()).copied()
    }
}

/// An error while computing layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutError {
    /// The tree is structurally invalid.
    Tree(TreeError),
    /// The layout engine rejected the styles.
    Engine(String),
    /// A node has no computed rectangle.
    MissingNode(u32),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Engine(message) => write!(f, "layout engine: {message}"),
            Self::MissingNode(id) => write!(f, "node {id} has no computed rectangle"),
        }
    }
}

impl std::error::Error for LayoutError {}

impl From<TreeError> for LayoutError {
    fn from(error: TreeError) -> Self {
        Self::Tree(error)
    }
}

/// Computes the geometry of a semantic tree.
#[derive(Clone, Debug, Default)]
pub struct LayoutEngine;

impl LayoutEngine {
    /// Creates an engine. It keeps no state between computations.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Computes the geometry of `tree` inside the given viewport.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::Tree`] for an invalid tree and
    /// [`LayoutError::Engine`] if the layout engine rejects a style.
    pub fn compute(
        &self,
        tree: &Tree,
        width: f32,
        height: f32,
        metrics: &dyn Metrics,
    ) -> Result<Layout, LayoutError> {
        tree.validate()?;
        let width = width.max(0.0);
        let height = height.max(0.0);

        let mut taffy: TaffyTree<()> = TaffyTree::new();
        let mut ids: Vec<Option<TaffyNodeId>> = vec![None; tree.nodes.len()];

        // The tree is pre-order, so every child has a higher index than its
        // parent. Building in reverse guarantees children exist first.
        for index in (0..tree.nodes.len()).rev() {
            let node = &tree.nodes[index];
            let mut style = style_for(node, metrics);
            if node.id == tree.root {
                style.size = TaffySize {
                    width: length(width),
                    height: length(height),
                };
            }
            let taffy_id = if node.children.is_empty() {
                taffy.new_leaf(style)
            } else {
                let children: Vec<TaffyNodeId> = node
                    .children
                    .iter()
                    .map(|child| ids[child.index()].expect("child is built before its parent"))
                    .collect();
                taffy.new_with_children(style, &children)
            }
            .map_err(|error| LayoutError::Engine(error.to_string()))?;
            ids[index] = Some(taffy_id);
        }

        let root = ids[tree.root.index()].expect("root is built last");
        taffy
            .compute_layout(
                root,
                TaffySize {
                    width: AvailableSpace::Definite(width),
                    height: AvailableSpace::Definite(height),
                },
            )
            .map_err(|error| LayoutError::Engine(error.to_string()))?;

        let root_layout = taffy
            .layout(root)
            .map_err(|error| LayoutError::Engine(error.to_string()))?;
        let mut layout = Layout {
            width: root_layout.size.width,
            height: root_layout.size.height,
            rects: vec![Rect::default(); tree.nodes.len()],
        };

        let mut stack = vec![(tree.root, 0.0_f32, 0.0_f32)];
        while let Some((id, origin_x, origin_y)) = stack.pop() {
            let taffy_id = ids[id.index()].expect("every node has a taffy node");
            let computed: &TaffyLayout = taffy
                .layout(taffy_id)
                .map_err(|error| LayoutError::Engine(error.to_string()))?;
            let x = origin_x + computed.location.x;
            let y = origin_y + computed.location.y;
            layout.rects[id.index()] = Rect {
                x,
                y,
                width: computed.size.width,
                height: computed.size.height,
            };
            for child in &tree.nodes[id.index()].children {
                stack.push((*child, x, y));
            }
        }

        Ok(layout)
    }
}

fn style_for(node: &Node, metrics: &dyn Metrics) -> Style {
    let mut style = Style::default();
    match node.kind {
        Kind::Row => {
            style.flex_direction = FlexDirection::Row;
        }
        Kind::Column => {
            style.flex_direction = FlexDirection::Column;
        }
        Kind::Text | Kind::Heading => {
            let size = metrics.measure(node.kind, node.props.text.as_deref().unwrap_or_default());
            style.size = TaffySize {
                width: length(size.width),
                height: length(size.height),
            };
            style.flex_shrink = 0.0;
        }
        Kind::Button => {
            let text = metrics.measure(node.kind, node.props.text.as_deref().unwrap_or_default());
            style.size = TaffySize {
                width: length(text.width + 24.0),
                height: length(text.height + 8.0),
            };
            style.flex_shrink = 0.0;
        }
        Kind::TextInput => {
            style.size = TaffySize {
                width: length(160.0),
                height: length(24.0),
            };
            style.flex_grow = 1.0;
        }
        Kind::Spacer => {
            style.flex_grow = 1.0;
        }
        Kind::View | Kind::Table | Kind::Tabs => {}
    }

    if node.props.grow > 0.0 {
        style.flex_grow = node.props.grow;
    }
    if node.props.padding > 0.0 {
        let padding = node.props.padding;
        style.padding = taffy::Rect {
            left: length(padding),
            right: length(padding),
            top: length(padding),
            bottom: length(padding),
        };
    }
    if node.props.gap > 0.0 {
        let gap = node.props.gap;
        style.gap = TaffySize {
            width: length(gap),
            height: length(gap),
        };
    }
    if node.props.min_width > 0.0 || node.props.min_height > 0.0 {
        style.min_size = TaffySize {
            width: length(node.props.min_width),
            height: length(node.props.min_height),
        };
    }
    style
}

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_core::{Column, Row, Spacer, Text, View};

    fn compute(tree: &Tree, width: f32, height: f32) -> Layout {
        LayoutEngine::new()
            .compute(tree, width, height, &MonospaceMetrics::default())
            .unwrap()
    }

    #[test]
    fn row_splits_width_and_respects_gap() {
        let tree = Row::new()
            .gap(10.0)
            .child(View::new().grow(1.0))
            .child(View::new().grow(1.0))
            .build();
        let layout = compute(&tree, 100.0, 20.0);
        let left = layout.rect(NodeId(1)).unwrap();
        let right = layout.rect(NodeId(2)).unwrap();
        assert!((left.width - 45.0).abs() < 0.01, "{left:?}");
        assert!((right.width - 45.0).abs() < 0.01, "{right:?}");
        assert!((right.x - 55.0).abs() < 0.01, "{right:?}");
    }

    #[test]
    fn padding_offsets_children() {
        let tree = Column::new().padding(10.0).child(Text::new("hola")).build();
        let layout = compute(&tree, 100.0, 100.0);
        let text = layout.rect(NodeId(1)).unwrap();
        assert!((text.x - 10.0).abs() < 0.01, "{text:?}");
        assert!((text.y - 10.0).abs() < 0.01, "{text:?}");
        assert!((text.width - 32.0).abs() < 0.01, "{text:?}");
        assert!((text.height - 16.0).abs() < 0.01, "{text:?}");
    }

    #[test]
    fn spacer_pushes_the_next_child() {
        let tree = Row::new()
            .child(Text::new("left"))
            .child(Spacer::new())
            .child(Text::new("right"))
            .build();
        let layout = compute(&tree, 100.0, 20.0);
        let right = layout.rect(NodeId(3)).unwrap();
        assert!((right.x + right.width - 100.0).abs() < 1.0, "{right:?}");
    }

    #[test]
    fn empty_tree_is_rejected() {
        let tree = Tree {
            root: NodeId(0),
            nodes: vec![],
        };
        let error = LayoutEngine::new()
            .compute(&tree, 10.0, 10.0, &MonospaceMetrics::default())
            .unwrap_err();
        assert!(matches!(error, LayoutError::Tree(TreeError::Empty)));
    }
}
