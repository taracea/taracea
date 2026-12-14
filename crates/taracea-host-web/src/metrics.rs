//! Text metrics measured by the browser.
//!
//! The host still owns layout; the browser only supplies advances and the font
//! box. JavaScript measures the same font the DOM renders with `canvas`, sends
//! per-codepoint advances plus the ascent/line box, and this type turns them
//! into the [`Metrics`] the shared layout engine consumes.
//!
//! Anything not in the table falls back to the deterministic rule (Unicode
//! display width times the cell width), so a Node smoke run and a missing font
//! keep working.

use std::collections::HashMap;

use taracea_core::prelude::{CellMetrics, Kind};
use taracea_layout::{Chrome, Cluster, Metrics, ShapedText};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

/// Advances and font box measured in the browser.
#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredMetrics {
    cell: CellMetrics,
    baseline: f32,
    advances: HashMap<char, f32>,
}

impl MeasuredMetrics {
    /// Creates metrics with no measured advances: every character falls back to
    /// the deterministic cell rule.
    #[must_use]
    pub fn monospace(cell: CellMetrics) -> Self {
        Self::new(cell, cell.height * 0.8)
    }

    /// Creates metrics from a cell size and a baseline.
    #[must_use]
    pub fn new(cell: CellMetrics, baseline: f32) -> Self {
        Self {
            cell,
            baseline,
            advances: HashMap::new(),
        }
    }

    /// The cell size measured by the browser.
    #[must_use]
    pub const fn cell(&self) -> CellMetrics {
        self.cell
    }

    /// Records the advance for one character. Non-finite or negative widths are
    /// ignored so a broken measurement cannot poison the layout.
    pub fn set_advance(&mut self, ch: char, width: f32) {
        if width.is_finite() && width >= 0.0 {
            self.advances.insert(ch, width);
        }
    }

    /// The advance for one character.
    #[must_use]
    pub fn advance(&self, ch: char) -> f32 {
        self.advances
            .get(&ch)
            .copied()
            .unwrap_or_else(|| UnicodeWidthChar::width(ch).unwrap_or(0) as f32 * self.cell.width)
    }
}

impl Metrics for MeasuredMetrics {
    fn shape(&self, _kind: Kind, text: &str) -> ShapedText {
        let mut clusters = Vec::new();
        let mut width = 0.0;
        for (start, grapheme) in text.grapheme_indices(true) {
            let advance: f32 = grapheme.chars().map(|ch| self.advance(ch)).sum();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cell() -> CellMetrics {
        CellMetrics::new(8.0, 16.0)
    }

    #[test]
    fn measured_advances_override_the_fallback() {
        let mut metrics = MeasuredMetrics::monospace(cell());
        metrics.set_advance('i', 3.0);
        assert_eq!(metrics.advance('i'), 3.0);
        assert_eq!(metrics.advance('M'), 8.0, "unmeasured ASCII falls back");
    }

    #[test]
    fn wide_characters_fall_back_to_two_cells() {
        let metrics = MeasuredMetrics::monospace(cell());
        assert_eq!(metrics.advance('日'), 16.0);
        assert_eq!(
            metrics.advance('\u{301}'),
            0.0,
            "combining marks add no cell"
        );
    }

    #[test]
    fn shaping_uses_the_measured_advances_and_the_font_box() {
        let mut metrics = MeasuredMetrics::new(cell(), 13.0);
        metrics.set_advance('W', 11.0);
        metrics.set_advance('i', 3.0);
        let shaped = metrics.shape(Kind::Text, "Wi");
        assert_eq!(shaped.width, 14.0);
        assert_eq!(shaped.height, 16.0);
        assert_eq!(shaped.ascent, 13.0);
        assert_eq!(shaped.clusters.len(), 2);
        assert_eq!(shaped.clusters[1].advance, 3.0);
    }

    #[test]
    fn a_broken_measurement_is_ignored() {
        let mut metrics = MeasuredMetrics::monospace(cell());
        metrics.set_advance('x', f32::NAN);
        metrics.set_advance('y', -1.0);
        assert_eq!(metrics.advance('x'), 8.0);
        assert_eq!(metrics.advance('y'), 8.0);
    }
}
