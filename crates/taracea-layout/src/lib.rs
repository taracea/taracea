//! Shared flex layout for every Taracea host.
//!
//! One implementation computes geometry for all media. The host supplies shaped
//! text and chrome metrics, and snaps the result: physical pixels in a window or
//! a browser, cells in a terminal. Because the engine is shared, two hosts never
//! disagree about order, proportions or wrapping — only about resolution.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

mod measure;
mod snap;
mod style;
mod text;

use std::fmt;

use taffy::TaffyTree;
use taffy::geometry::Size as TaffySize;
use taffy::style::AvailableSpace;
use taffy::tree::LayoutOutput;

use taracea_core::{Kind, Node, NodeId, Size, Tree, ValidationError};

pub use snap::{
    Medium, SnappedLayout, SnappedRect, SnappedTextBlock, SnappedTextLine, snap_cells, snap_pixels,
};
pub use text::{Chrome, Cluster, Metrics, MonospaceMetrics, ShapedText};

/// The parity epsilon in logical units.
pub const EPSILON: f32 = 0.01;

/// The inputs of one layout pass.
pub struct LayoutRequest<'a> {
    /// The validated semantic tree.
    pub tree: &'a Tree,
    /// The viewport in logical units.
    pub viewport: Size,
    /// Host shaping and chrome.
    pub metrics: &'a dyn Metrics,
}

/// A rectangle in logical units, relative to the viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Horizontal origin.
    pub x: f32,
    /// Vertical origin.
    pub y: f32,
    /// Width in logical units.
    pub width: f32,
    /// Height in logical units.
    pub height: f32,
}

impl Rect {
    /// The right edge.
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// The bottom edge.
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }
}

/// One broken line, placed in the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLine {
    /// Byte offset in the node's full text.
    pub byte_start: u32,
    /// Byte offset after the line, exclusive.
    pub byte_end: u32,
    /// The line box.
    pub rect: Rect,
    /// Absolute baseline.
    pub baseline: f32,
}

/// The text of one node, broken at its final content width.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBlock {
    /// The node the block belongs to.
    pub node: NodeId,
    /// Broken line boxes in order.
    pub lines: Vec<TextLine>,
    /// A line is wider than the content box, or the text is taller than it.
    pub overflow: bool,
}

/// The computed geometry of a tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The viewport used for the computation.
    pub viewport: Size,
    /// One rectangle per node, indexed by [`NodeId`].
    pub rects: Vec<Rect>,
    /// Text blocks in pre-order.
    pub text: Vec<TextBlock>,
}

impl Layout {
    /// Returns the rectangle of a node.
    #[must_use]
    pub fn rect(&self, id: NodeId) -> Option<Rect> {
        self.rects.get(id.index()).copied()
    }

    /// Returns the text block of a node.
    #[must_use]
    pub fn text_block(&self, id: NodeId) -> Option<&TextBlock> {
        self.text.iter().find(|block| block.node == id)
    }
}

/// The reason a layout pass failed.
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutError {
    /// The tree is invalid or exceeds the limits.
    Tree(ValidationError),
    /// The viewport is not a finite, non-negative size.
    Viewport {
        /// Requested width.
        width: f32,
        /// Requested height.
        height: f32,
    },
    /// The host returned an invalid shape or an inconsistent layout.
    Metrics(String),
    /// The layout engine rejected a style.
    Engine(String),
    /// A node has no computed rectangle.
    MissingRect(NodeId),
    /// The pixel scale is not a positive finite number.
    Scale(f32),
    /// A cell size is not a positive finite number.
    Cell {
        /// Requested cell width.
        width: f32,
        /// Requested cell height.
        height: f32,
    },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Viewport { width, height } => {
                write!(f, "invalid viewport: {width} x {height}")
            }
            Self::Metrics(message) => write!(f, "metrics: {message}"),
            Self::Engine(message) => write!(f, "layout engine: {message}"),
            Self::MissingRect(id) => write!(f, "node {} has no rectangle", id.0),
            Self::Scale(scale) => write!(f, "invalid scale: {scale}"),
            Self::Cell { width, height } => write!(f, "invalid cell: {width} x {height}"),
        }
    }
}

impl std::error::Error for LayoutError {}

impl From<ValidationError> for LayoutError {
    fn from(error: ValidationError) -> Self {
        Self::Tree(error)
    }
}

/// Computes the shared geometry of a tree.
///
/// # Errors
///
/// Returns an error for an invalid tree, viewport, host metric or a rejected
/// style. The engine never panics on bad host input.
pub fn compute(request: LayoutRequest<'_>) -> Result<Layout, LayoutError> {
    tree_checked(request, true)
}

/// Computes geometry for a tree the caller already validated.
///
/// A host that enforces its own [`Limits`](taracea_core::Limits) should validate
/// once and call this function; [`compute`] validates again with the V1 default
/// limits. Passing an unvalidated tree is a host bug and may reach a taffy
/// error.
///
/// # Errors
///
/// Returns an error for an invalid viewport, host metric or a rejected style.
pub fn compute_validated(request: LayoutRequest<'_>) -> Result<Layout, LayoutError> {
    tree_checked(request, false)
}

fn tree_checked(request: LayoutRequest<'_>, validate: bool) -> Result<Layout, LayoutError> {
    let LayoutRequest {
        tree,
        viewport,
        metrics,
    } = request;

    if !viewport.width.is_finite()
        || viewport.width < 0.0
        || !viewport.height.is_finite()
        || viewport.height < 0.0
    {
        return Err(LayoutError::Viewport {
            width: viewport.width,
            height: viewport.height,
        });
    }
    if validate {
        tree.validate().map_err(LayoutError::Tree)?;
    }

    let mut taffy: TaffyTree<measure::Leaf> = TaffyTree::new();
    taffy.disable_rounding();
    let mut ids: Vec<Option<taffy::NodeId>> = vec![None; tree.len()];

    // Pre-order guarantees that a child has a higher index than its parent, so
    // building in reverse builds every child before it is attached.
    for index in (0..tree.len()).rev() {
        let node = &tree.nodes[index];
        let style = style::style_for(node, viewport, node.id == tree.root);
        let taffy_id = if node.kind.is_leaf() {
            let leaf = measure::Leaf {
                kind: node.kind,
                text: leaf_text(node),
                wrap: node.props.wrap,
                chrome: metrics.chrome(node.kind),
            };
            taffy
                .new_leaf_with_context(style, leaf)
                .map_err(engine_error)?
        } else {
            let children: Vec<taffy::NodeId> = node
                .children
                .iter()
                .map(|child| ids[child.index()].expect("children are built before their parent"))
                .collect();
            taffy
                .new_with_children(style, &children)
                .map_err(engine_error)?
        };
        ids[index] = Some(taffy_id);
    }

    let root_id = ids[tree.root.index()].expect("the root is built last");
    let mut cache = text::ShapeCache::new(metrics);
    let mut failure = None;
    taffy
        .compute_layout_with_measure(
            root_id,
            TaffySize {
                width: AvailableSpace::Definite(viewport.width),
                height: AvailableSpace::Definite(viewport.height),
            },
            |input, _node, context, style| {
                let Some(leaf) = context else {
                    return LayoutOutput::from_outer_size(TaffySize::ZERO);
                };
                match measure::leaf_layout(leaf, input, style, &mut cache) {
                    Ok(output) => output,
                    Err(error) => {
                        failure.get_or_insert(error);
                        LayoutOutput::from_outer_size(TaffySize::ZERO)
                    }
                }
            },
        )
        .map_err(engine_error)?;
    if let Some(error) = failure {
        return Err(error);
    }

    let parents = parent_indices(tree);
    let mut rects = vec![Rect::default(); tree.len()];
    for (index, node) in tree.nodes.iter().enumerate() {
        let id = ids[index].ok_or(LayoutError::MissingRect(node.id))?;
        let taffy_layout = taffy.layout(id).map_err(engine_error)?;
        let (parent_x, parent_y) = match parents[index] {
            Some(parent) => (rects[parent].x, rects[parent].y),
            None => (0.0, 0.0),
        };
        rects[index] = Rect {
            x: parent_x + taffy_layout.location.x,
            y: parent_y + taffy_layout.location.y,
            width: taffy_layout.size.width,
            height: taffy_layout.size.height,
        };
    }

    let text = text_blocks(tree, &rects, &mut cache)?;

    Ok(Layout {
        viewport,
        rects,
        text,
    })
}

fn engine_error(error: taffy::TaffyError) -> LayoutError {
    LayoutError::Engine(error.to_string())
}

fn parent_indices(tree: &Tree) -> Vec<Option<usize>> {
    let mut parents = vec![None; tree.len()];
    for node in &tree.nodes {
        for child in &node.children {
            parents[child.index()] = Some(node.id.index());
        }
    }
    parents
}

fn leaf_text(node: &Node) -> String {
    match node.kind {
        Kind::Text | Kind::Heading => node.props.text.clone().unwrap_or_default(),
        Kind::Button => node
            .props
            .text
            .clone()
            .unwrap_or_default()
            .replace('\n', " "),
        Kind::TextBox => node
            .props
            .value
            .clone()
            .unwrap_or_default()
            .replace('\n', " "),
        Kind::Container | Kind::Row | Kind::Column | Kind::Spacer | Kind::Table | Kind::TabList => {
            String::new()
        }
    }
}

fn text_blocks(
    tree: &Tree,
    rects: &[Rect],
    cache: &mut text::ShapeCache<'_>,
) -> Result<Vec<TextBlock>, LayoutError> {
    let mut blocks = Vec::new();
    for node in &tree.nodes {
        let Some((text, wrap)) = visual_text(node) else {
            continue;
        };
        let rect = rects[node.id.index()];
        let padding = match node.kind {
            Kind::Button | Kind::TextBox => cache.chrome(node.kind).padding,
            _ => node.props.padding,
        };
        let content = Rect {
            x: rect.x + padding.left,
            y: rect.y + padding.top,
            width: (rect.width - padding.left - padding.right).max(0.0),
            height: (rect.height - padding.top - padding.bottom).max(0.0),
        };
        let ranges = cache.break_ranges(
            node.kind,
            &text,
            if wrap { Some(content.width) } else { None },
        )?;
        let (line_height, ascent) = cache.line_metrics(node.kind)?;

        let mut lines = Vec::with_capacity(ranges.len());
        let mut y = content.y;
        for range in &ranges {
            lines.push(TextLine {
                byte_start: range.byte_start,
                byte_end: range.byte_end,
                rect: Rect {
                    x: content.x,
                    y,
                    width: range.width,
                    height: line_height,
                },
                baseline: y + ascent,
            });
            y += line_height;
        }

        let width_overflow = lines
            .iter()
            .any(|line| line.rect.width > content.width + EPSILON);
        let height_overflow = lines.len() as f32 * line_height > content.height + EPSILON;

        blocks.push(TextBlock {
            node: node.id,
            lines,
            overflow: width_overflow || height_overflow,
        });
    }
    Ok(blocks)
}

/// The text a host paints and whether the kind wraps.
///
/// Buttons and text boxes are single-line: a hard break becomes a space so the
/// byte offsets still match the original text.
fn visual_text(node: &Node) -> Option<(String, bool)> {
    match node.kind {
        Kind::Text | Kind::Heading => {
            Some((node.props.text.clone().unwrap_or_default(), node.props.wrap))
        }
        Kind::Button => Some((
            node.props
                .text
                .clone()
                .unwrap_or_default()
                .replace('\n', " "),
            false,
        )),
        Kind::TextBox => Some((
            node.props
                .value
                .clone()
                .unwrap_or_default()
                .replace('\n', " "),
            false,
        )),
        Kind::Container | Kind::Row | Kind::Column | Kind::Spacer | Kind::Table | Kind::TabList => {
            None
        }
    }
}
