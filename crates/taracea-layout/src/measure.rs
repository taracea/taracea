//! Leaf measurement for the taffy pass.

use taffy::geometry::Size as TaffySize;
use taffy::style::{AvailableSpace, Style};
use taffy::tree::{LayoutInput, LayoutOutput};

use taracea_core::Kind;

use crate::LayoutError;
use crate::text::{Chrome, ShapeCache};

/// The data the measure function needs for one leaf.
pub(crate) struct Leaf {
    pub kind: Kind,
    pub text: String,
    pub wrap: bool,
    pub chrome: Chrome,
}

/// Measures one leaf through taffy's leaf rules.
///
/// `compute_leaf_layout` applies style size, padding, min/max and box sizing
/// around the content size returned by the inner function.
pub(crate) fn leaf_layout(
    leaf: &Leaf,
    input: LayoutInput,
    style: &Style,
    cache: &mut ShapeCache<'_>,
) -> Result<LayoutOutput, LayoutError> {
    let mut failure = None;
    let output = taffy::compute::compute_leaf_layout(
        input,
        style,
        |_, _| 0.0,
        |known, available| match content_size(leaf, known, available, cache) {
            Ok(size) => size,
            Err(error) => {
                failure.get_or_insert(error);
                TaffySize::ZERO
            }
        },
    );
    match failure {
        Some(error) => Err(error),
        None => Ok(output),
    }
}

fn content_size(
    leaf: &Leaf,
    known: TaffySize<Option<f32>>,
    available: TaffySize<AvailableSpace>,
    cache: &mut ShapeCache<'_>,
) -> Result<TaffySize<f32>, LayoutError> {
    match leaf.kind {
        Kind::Spacer => Ok(TaffySize::ZERO),
        Kind::Text | Kind::Heading => measure_text(leaf, known.width, available.width, cache),
        Kind::Button => measure_button(leaf, cache),
        Kind::TextBox => measure_textbox(leaf, cache),
        Kind::Container | Kind::Row | Kind::Column | Kind::Table | Kind::TabList => {
            Ok(TaffySize::ZERO)
        }
    }
}

fn measure_text(
    leaf: &Leaf,
    known_width: Option<f32>,
    available_width: AvailableSpace,
    cache: &mut ShapeCache<'_>,
) -> Result<TaffySize<f32>, LayoutError> {
    let (line_height, _) = cache.line_metrics(leaf.kind)?;
    let max_content = cache.max_content(leaf.kind, &leaf.text)?;

    let width = match known_width {
        Some(width) if width.is_finite() => width,
        _ => {
            if leaf.wrap {
                let min_content = cache.min_content(leaf.kind, &leaf.text)?;
                match available_width {
                    AvailableSpace::Definite(available) if available.is_finite() => {
                        available.max(min_content).min(max_content)
                    }
                    AvailableSpace::MinContent => min_content,
                    AvailableSpace::MaxContent | AvailableSpace::Definite(_) => max_content,
                }
            } else {
                max_content
            }
        }
    };

    let lines = if leaf.wrap {
        cache.break_ranges(leaf.kind, &leaf.text, Some(width))?
    } else {
        cache.break_ranges(leaf.kind, &leaf.text, None)?
    };

    Ok(TaffySize {
        width,
        height: lines.len() as f32 * line_height,
    })
}

fn measure_button(leaf: &Leaf, cache: &mut ShapeCache<'_>) -> Result<TaffySize<f32>, LayoutError> {
    let (line_height, _) = cache.line_metrics(leaf.kind)?;
    let content_width = cache.max_content(leaf.kind, &leaf.text)?;
    let lines = cache.break_ranges(leaf.kind, &leaf.text, None)?.len();
    let padding = leaf.chrome.padding;

    Ok(TaffySize {
        width: (content_width + padding.left + padding.right).max(leaf.chrome.min_size.width),
        height: (lines as f32 * line_height + padding.top + padding.bottom)
            .max(leaf.chrome.min_size.height),
    })
}

fn measure_textbox(leaf: &Leaf, cache: &mut ShapeCache<'_>) -> Result<TaffySize<f32>, LayoutError> {
    let (line_height, _) = cache.line_metrics(leaf.kind)?;
    let padding = leaf.chrome.padding;

    Ok(TaffySize {
        width: (padding.left + padding.right).max(leaf.chrome.min_size.width),
        height: (line_height + padding.top + padding.bottom).max(leaf.chrome.min_size.height),
    })
}
