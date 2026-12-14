//! Painting a snapped tree into a cell screen.

use std::borrow::Cow;

use taracea_core::prelude::*;
use taracea_layout::{SnappedLayout, SnappedTextLine};
use unicode_width::UnicodeWidthChar;

use crate::cell::{Attrs, Screen};
use crate::focus;

/// Paints text and the focus ring for the committed frame.
pub(crate) fn paint(
    screen: &mut Screen,
    tree: &Tree,
    snapped: &SnappedLayout,
    focus: Option<NodeId>,
) {
    let disabled = focus::disabled_flags(tree);
    for block in &snapped.text {
        let Some(node) = tree.node(block.node) else {
            continue;
        };
        let Some(text) = visual_text(node) else {
            continue;
        };
        let attrs = attrs_for(node, disabled[node.id.index()]);
        let Some(rect) = snapped.rects.get(node.id.index()) else {
            continue;
        };
        for line in &block.lines {
            paint_line(screen, rect.x, rect.width, line, &text, attrs);
        }
    }

    if let Some(focus) = focus
        && let Some(rect) = snapped.rects.get(focus.index())
        && rect.width > 0
        && rect.height > 0
    {
        screen.style_rect(
            rect.x.max(0) as usize,
            rect.y.max(0) as usize,
            rect.width as usize,
            rect.height as usize,
            Attrs::REVERSE,
        );
    }
}

/// The text a node paints, mirroring the layout engine's byte ranges.
fn visual_text(node: &Node) -> Option<Cow<'_, str>> {
    match node.kind {
        Kind::Text | Kind::Heading => node
            .props
            .text
            .as_deref()
            .map(Cow::Borrowed)
            .or(Some(Cow::Borrowed(""))),
        Kind::Button => Some(replace_newlines(node.props.text.as_deref().unwrap_or(""))),
        Kind::TextBox => Some(replace_newlines(node.props.value.as_deref().unwrap_or(""))),
        Kind::Container | Kind::Row | Kind::Column | Kind::Spacer | Kind::Table | Kind::TabList => {
            None
        }
    }
}

fn replace_newlines(text: &str) -> Cow<'_, str> {
    if text.contains('\n') {
        Cow::Owned(text.replace('\n', " "))
    } else {
        Cow::Borrowed(text)
    }
}

fn attrs_for(node: &Node, disabled: bool) -> Attrs {
    let mut attrs = Attrs::NONE;
    if disabled {
        attrs |= Attrs::DIM;
    }
    if matches!(node.kind, Kind::Heading) || matches!(node.role, Role::Tab) {
        attrs |= Attrs::BOLD;
    }
    if node.state.selected == Some(true) {
        attrs |= Attrs::UNDERLINE;
    }
    attrs
}

fn paint_line(
    screen: &mut Screen,
    node_x: i32,
    node_width: i32,
    line: &SnappedTextLine,
    text: &str,
    attrs: Attrs,
) {
    if line.rect.y < 0 || line.rect.y as usize >= screen.height() {
        return;
    }
    let x = line.rect.x.max(0) as usize;
    let node_right = node_x.max(0) as usize + node_width.max(0) as usize;
    let limit = node_right.min(screen.width());
    if x >= limit {
        return;
    }
    let slice = text
        .get(line.byte_start as usize..line.byte_end as usize)
        .unwrap_or_default();
    paint_text(screen, x, line.rect.y as usize, slice, attrs, limit - x);
}

/// Paints one line, truncating at the available width with an ellipsis.
fn paint_text(screen: &mut Screen, x: usize, y: usize, text: &str, attrs: Attrs, max_width: usize) {
    let limit = x + max_width;
    let mut cursor = x;
    let mut last_base = None;
    let mut truncated = false;
    let mut chars = text.chars().peekable();

    while let Some(&ch) = chars.peek() {
        if ch == '\n' || ch == '\r' {
            chars.next();
            continue;
        }
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width == 0 {
            chars.next();
            continue;
        }
        if cursor + width > limit {
            truncated = true;
            break;
        }
        screen.put(cursor, y, ch, attrs);
        last_base = Some(cursor);
        cursor += width;
        chars.next();
    }

    if truncated {
        if cursor < limit {
            screen.put_ellipsis(cursor, y, attrs);
        } else if let Some(last) = last_base {
            screen.put_ellipsis(last, y, attrs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_truncates_with_an_ellipsis() {
        let mut screen = Screen::new(8, 1);
        paint_text(&mut screen, 0, 0, "abcdefghij", Attrs::NONE, 5);
        assert_eq!(screen.text(), "abcd…   ");
    }

    #[test]
    fn an_exact_fit_has_no_ellipsis() {
        let mut screen = Screen::new(8, 1);
        paint_text(&mut screen, 0, 0, "abcde", Attrs::NONE, 5);
        assert_eq!(screen.text(), "abcde   ");
    }

    #[test]
    fn a_wide_glyph_that_does_not_fit_becomes_an_ellipsis() {
        let mut screen = Screen::new(8, 1);
        paint_text(&mut screen, 0, 0, "a日本", Attrs::NONE, 2);
        assert_eq!(screen.text(), "a…      ");
    }

    #[test]
    fn hard_breaks_are_skipped_inside_a_line() {
        let mut screen = Screen::new(8, 1);
        paint_text(&mut screen, 0, 0, "a\nb", Attrs::NONE, 4);
        assert_eq!(screen.text(), "ab      ");
    }
}
