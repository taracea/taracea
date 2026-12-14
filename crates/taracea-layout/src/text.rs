//! Text metrics, shaping input and line breaking.
//!
//! The host shapes clusters; the engine owns the breaks. Everything here is
//! deterministic for the same metrics and the same text.

use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use taracea_core::{CellMetrics, Kind, Size, Thickness};
use unicode_linebreak::linebreaks;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{EPSILON, LayoutError};

/// One grapheme cluster shaped by the host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    /// Byte offset where the cluster starts.
    pub byte_start: u32,
    /// Byte offset where the cluster ends, exclusive.
    pub byte_end: u32,
    /// Advance width in logical units; zero for combining marks.
    pub advance: f32,
}

/// A shaped paragraph: one line height, one ascent and its clusters.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapedText {
    /// Sum of cluster advances.
    pub width: f32,
    /// Line height for the kind.
    pub height: f32,
    /// Baseline distance from the line top.
    pub ascent: f32,
    /// Grapheme clusters in logical order.
    pub clusters: Vec<Cluster>,
}

/// Host chrome for a leaf kind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Chrome {
    /// Padding inside the host widget.
    pub padding: Thickness,
    /// Host minimum size.
    pub min_size: Size,
}

/// Host-supplied shaping and chrome.
///
/// Shaping belongs to the host because it is where platforms differ. Line
/// breaking does not: the engine consumes the clusters and decides the breaks.
pub trait Metrics {
    /// Shapes one paragraph. The text never contains `\n`.
    fn shape(&self, kind: Kind, text: &str) -> ShapedText;

    /// Returns the host chrome for a leaf kind.
    fn chrome(&self, kind: Kind) -> Chrome;
}

/// A deterministic monospace metric for tests, the headless host and terminals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonospaceMetrics {
    /// Cell advance and line height.
    pub cell: CellMetrics,
    /// Baseline distance from the line top.
    pub baseline: f32,
}

impl MonospaceMetrics {
    /// Creates metrics with a baseline at 80% of the cell height.
    #[must_use]
    pub fn new(cell: CellMetrics) -> Self {
        Self {
            cell,
            baseline: cell.height * 0.8,
        }
    }

    /// Overrides the baseline distance.
    #[must_use]
    pub fn with_baseline(mut self, baseline: f32) -> Self {
        self.baseline = baseline;
        self
    }
}

impl Default for MonospaceMetrics {
    fn default() -> Self {
        Self::new(CellMetrics::new(8.0, 16.0))
    }
}

impl Metrics for MonospaceMetrics {
    fn shape(&self, _kind: Kind, text: &str) -> ShapedText {
        let mut clusters = Vec::new();
        let mut width = 0.0;
        for (start, grapheme) in text.grapheme_indices(true) {
            let advance = UnicodeWidthStr::width(grapheme) as f32 * self.cell.width;
            clusters.push(Cluster {
                byte_start: start as u32,
                byte_end: (start + grapheme.len()) as u32,
                advance,
            });
            width += advance;
        }
        ShapedText {
            width,
            height: self.cell.height,
            ascent: self.baseline,
            clusters,
        }
    }

    fn chrome(&self, _kind: Kind) -> Chrome {
        Chrome::default()
    }
}

/// One broken line before it is placed in a rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LineRange {
    pub byte_start: u32,
    pub byte_end: u32,
    pub width: f32,
}

/// Shapes and caches paragraphs for one layout pass.
pub(crate) struct ShapeCache<'a> {
    metrics: &'a dyn Metrics,
    shapes: HashMap<(u8, String), Rc<ShapedText>>,
}

impl<'a> ShapeCache<'a> {
    pub(crate) fn new(metrics: &'a dyn Metrics) -> Self {
        Self {
            metrics,
            shapes: HashMap::new(),
        }
    }

    pub(crate) fn chrome(&self, kind: Kind) -> Chrome {
        self.metrics.chrome(kind)
    }

    pub(crate) fn shape(&mut self, kind: Kind, text: &str) -> Result<Rc<ShapedText>, LayoutError> {
        let key = (kind as u8, text.to_owned());
        if let Some(shape) = self.shapes.get(&key) {
            return Ok(Rc::clone(shape));
        }
        let shape = self.metrics.shape(kind, text);
        validate_shape(kind, text, &shape)?;
        let shape = Rc::new(shape);
        self.shapes.insert(key, Rc::clone(&shape));
        Ok(shape)
    }

    /// The line height and ascent of a kind, independent of the text.
    pub(crate) fn line_metrics(&mut self, kind: Kind) -> Result<(f32, f32), LayoutError> {
        let shape = self.shape(kind, "")?;
        Ok((shape.height, shape.ascent))
    }

    /// The widest paragraph with no soft breaks taken.
    pub(crate) fn max_content(&mut self, kind: Kind, text: &str) -> Result<f32, LayoutError> {
        let mut widest: f32 = 0.0;
        for (start, end) in paragraphs(text) {
            let shape = self.shape(kind, &text[start..end])?;
            widest = widest.max(shape.width);
        }
        Ok(widest)
    }

    /// The widest unbreakable segment.
    pub(crate) fn min_content(&mut self, kind: Kind, text: &str) -> Result<f32, LayoutError> {
        let mut widest: f32 = 0.0;
        for (start, end) in paragraphs(text) {
            let paragraph = &text[start..end];
            let shape = self.shape(kind, paragraph)?;
            let allowed = allowed_breaks(paragraph, &shape);
            let mut segment_start = 0;
            let mut width = 0.0;
            for (index, cluster) in shape.clusters.iter().enumerate() {
                width += cluster.advance;
                if allowed.contains(&(index + 1)) {
                    widest = widest.max(width);
                    width = 0.0;
                    segment_start = index + 1;
                }
            }
            if segment_start < shape.clusters.len() {
                widest = widest.max(width);
            }
        }
        Ok(widest)
    }

    /// Breaks `text` into lines that cover every byte.
    ///
    /// A `max_width` of `None` means one line per hard-broken paragraph. The
    /// byte ranges include the trailing `\n` of each paragraph.
    pub(crate) fn break_ranges(
        &mut self,
        kind: Kind,
        text: &str,
        max_width: Option<f32>,
    ) -> Result<Vec<LineRange>, LayoutError> {
        let mut lines = Vec::new();
        for (start, end) in paragraphs(text) {
            let paragraph = &text[start..end];
            let shape = self.shape(kind, paragraph)?;
            let allowed = allowed_breaks(paragraph, &shape);
            let mut paragraph_lines = Vec::new();
            match max_width {
                Some(width) if width.is_finite() => {
                    greedy(&shape, &allowed, width, start, &mut paragraph_lines);
                }
                _ => paragraph_lines.push(LineRange {
                    byte_start: start as u32,
                    byte_end: end as u32,
                    width: shape.width,
                }),
            }
            if end < text.len() {
                debug_assert_eq!(text.as_bytes()[end], b'\n');
                if let Some(last) = paragraph_lines.last_mut() {
                    last.byte_end = (end + 1) as u32;
                }
            }
            lines.extend(paragraph_lines);
        }
        Ok(lines)
    }
}

fn greedy(
    shape: &ShapedText,
    allowed: &HashSet<usize>,
    max_width: f32,
    offset: usize,
    lines: &mut Vec<LineRange>,
) {
    let count = shape.clusters.len();
    if count == 0 {
        lines.push(LineRange {
            byte_start: offset as u32,
            byte_end: offset as u32,
            width: 0.0,
        });
        return;
    }

    let mut line_start = 0;
    while line_start < count {
        let mut width = 0.0;
        let mut index = line_start;
        let mut last_break = None;

        while index < count {
            let advance = shape.clusters[index].advance;
            if width + advance > max_width + EPSILON {
                if index == line_start {
                    index += 1;
                }
                break;
            }
            width += advance;
            index += 1;
            if allowed.contains(&index) {
                last_break = Some(index);
            }
        }

        let line_end = if index == count {
            count
        } else if let Some(last_break) = last_break {
            last_break
        } else {
            index.max(line_start + 1)
        };

        let mut line_width = 0.0;
        for cluster in &shape.clusters[line_start..line_end] {
            line_width += cluster.advance;
        }
        let byte_start = offset + shape.clusters[line_start].byte_start as usize;
        let byte_end = offset + shape.clusters[line_end - 1].byte_end as usize;
        lines.push(LineRange {
            byte_start: byte_start as u32,
            byte_end: byte_end as u32,
            width: line_width,
        });
        line_start = line_end;
    }
}

/// Byte ranges of the paragraphs separated by `\n`.
///
/// A trailing `\n` does not create an extra empty paragraph, and empty text has
/// one empty paragraph.
fn paragraphs(text: &str) -> Vec<(usize, usize)> {
    let mut paragraphs = Vec::new();
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            paragraphs.push((start, index));
            start = index + 1;
        }
    }
    if start < text.len() || paragraphs.is_empty() {
        paragraphs.push((start, text.len()));
    }
    paragraphs
}

fn allowed_breaks(paragraph: &str, shape: &ShapedText) -> HashSet<usize> {
    let boundaries: HashSet<usize> = linebreaks(paragraph).map(|(index, _)| index).collect();
    let mut allowed = HashSet::new();
    for (index, cluster) in shape.clusters.iter().enumerate() {
        if boundaries.contains(&(cluster.byte_end as usize)) {
            allowed.insert(index + 1);
        }
    }
    allowed.insert(shape.clusters.len());
    allowed
}

fn validate_shape(kind: Kind, text: &str, shape: &ShapedText) -> Result<(), LayoutError> {
    let fail = |message: &str| {
        Err(LayoutError::Metrics(format!(
            "shape({}, {:?}): {message}",
            kind.as_str(),
            truncate(text)
        )))
    };

    if !shape.width.is_finite() || shape.width < 0.0 {
        return fail("width must be finite and non-negative");
    }
    if !shape.height.is_finite() || shape.height <= 0.0 {
        return fail("height must be finite and positive");
    }
    if !shape.ascent.is_finite() || shape.ascent < 0.0 || shape.ascent > shape.height + EPSILON {
        return fail("ascent must be within the line height");
    }

    let mut cursor = 0;
    let mut width = 0.0;
    for cluster in &shape.clusters {
        if !cluster.advance.is_finite() || cluster.advance < 0.0 {
            return fail("advance must be finite and non-negative");
        }
        if cluster.byte_start as usize != cursor {
            return fail("clusters must be contiguous");
        }
        let start = cluster.byte_start as usize;
        let end = cluster.byte_end as usize;
        if end <= start || end > text.len() {
            return fail("cluster byte range is invalid");
        }
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            return fail("cluster byte range is not a UTF-8 boundary");
        }
        cursor = end;
        width += cluster.advance;
    }

    if !shape.clusters.is_empty() && cursor != text.len() {
        return fail("clusters must cover the whole paragraph");
    }
    if !text.is_empty() && shape.clusters.is_empty() {
        return fail("non-empty text has no clusters");
    }
    if (width - shape.width).abs() > EPSILON {
        return fail("width is not the sum of the advances");
    }
    Ok(())
}

fn truncate(text: &str) -> String {
    const LIMIT: usize = 32;
    if text.chars().count() <= LIMIT {
        text.to_owned()
    } else {
        let prefix: String = text.chars().take(LIMIT).collect();
        format!("{prefix}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(metrics: &MonospaceMetrics) -> ShapeCache<'_> {
        ShapeCache::new(metrics)
    }

    #[test]
    fn paragraphs_skip_a_trailing_break() {
        assert_eq!(paragraphs(""), vec![(0, 0)]);
        assert_eq!(paragraphs("a\nb"), vec![(0, 1), (2, 3)]);
        assert_eq!(paragraphs("a\n"), vec![(0, 1)]);
        assert_eq!(paragraphs("a\n\nb"), vec![(0, 1), (2, 2), (3, 4)]);
    }

    #[test]
    fn hard_breaks_are_covered_by_the_ranges() {
        let metrics = MonospaceMetrics::default();
        let mut cache = cache(&metrics);
        let lines = cache.break_ranges(Kind::Text, "ab\ncd", None).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].byte_start, 0);
        assert_eq!(lines[0].byte_end, 3);
        assert_eq!(lines[1].byte_start, 3);
        assert_eq!(lines[1].byte_end, 5);
    }

    #[test]
    fn wraps_at_spaces_and_keeps_every_byte() {
        let metrics = MonospaceMetrics::default();
        let mut cache = cache(&metrics);
        let text = "one two three";
        let lines = cache
            .break_ranges(Kind::Text, text, Some(metrics.cell.width * 8.0))
            .unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            &text[lines[0].byte_start as usize..lines[0].byte_end as usize],
            "one two "
        );
        assert_eq!(
            &text[lines[1].byte_start as usize..lines[1].byte_end as usize],
            "three"
        );
    }

    #[test]
    fn min_content_is_the_widest_word() {
        let metrics = MonospaceMetrics::default();
        let mut cache = cache(&metrics);
        assert_eq!(
            cache.min_content(Kind::Text, "one three").unwrap(),
            metrics.cell.width * 5.0
        );
        assert_eq!(
            cache.max_content(Kind::Text, "one three").unwrap(),
            metrics.cell.width * 9.0
        );
    }

    #[test]
    fn rejects_a_width_that_is_not_the_advance_sum() {
        let metrics = MonospaceMetrics::default();
        let mut cache = cache(&metrics);
        struct Broken;
        impl Metrics for Broken {
            fn shape(&self, _kind: Kind, text: &str) -> ShapedText {
                ShapedText {
                    width: 100.0,
                    height: 16.0,
                    ascent: 12.0,
                    clusters: text
                        .grapheme_indices(true)
                        .map(|(start, grapheme)| Cluster {
                            byte_start: start as u32,
                            byte_end: (start + grapheme.len()) as u32,
                            advance: 8.0,
                        })
                        .collect(),
                }
            }
            fn chrome(&self, _kind: Kind) -> Chrome {
                Chrome::default()
            }
        }
        let broken = Broken;
        let mut broken_cache = ShapeCache::new(&broken);
        assert!(matches!(
            broken_cache.shape(Kind::Text, "a"),
            Err(LayoutError::Metrics(_))
        ));
        let _ = cache.shape(Kind::Text, "a");
    }
}
