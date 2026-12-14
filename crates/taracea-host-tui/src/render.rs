//! Painting a snapped tree into a cell screen.

use std::borrow::Cow;

use taracea_core::prelude::*;
use taracea_layout::{SnappedLayout, SnappedTextLine};
use unicode_width::UnicodeWidthChar;

use crate::cell::{Attrs, Screen, Style};
use crate::theme::Palette;
use taracea_host_core::focus;
use taracea_host_core::scroll::{Clip, ScrollView};

/// Paints text, the selection and the focus ring for the committed frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    screen: &mut Screen,
    tree: &Tree,
    snapped: &SnappedLayout,
    focus: Option<NodeId>,
    caret: Option<usize>,
    selection: Option<(usize, usize)>,
    scroll: &ScrollView,
    palette: Palette,
) {
    let disabled = focus::disabled_flags(tree);
    for block in &snapped.text {
        let Some(node) = tree.node(block.node) else {
            continue;
        };
        let Some(text) = visual_text(node) else {
            continue;
        };
        let style = style_for(node, disabled[node.id.index()], palette);
        let Some(rect) = snapped.rects.get(node.id.index()) else {
            continue;
        };
        let offset = scroll.offset(node.id);
        let offset_x = scroll.offset_x(node.id);
        let clip = scroll.clip(node.id);
        let selected = if Some(node.id) == focus {
            selection
        } else {
            None
        };
        for line in &block.lines {
            paint_line(
                screen,
                line,
                &text,
                style,
                selected,
                palette.selection(),
                LineContext {
                    node_x: rect.x,
                    node_width: rect.width,
                    offset,
                    offset_x,
                    clip,
                },
            );
        }
    }

    if let Some(focus) = focus
        && let Some(rect) = snapped.rects.get(focus.index())
        && rect.width > 0
        && rect.height > 0
    {
        let offset = scroll.offset(focus);
        let clip = scroll.clip(focus);
        let x = rect.x.max(0);
        let y = (rect.y - offset).max(clip.map_or(i32::MIN, |clip| clip.y0));
        let right = rect.x + rect.width;
        let bottom = rect.y - offset + rect.height;
        let bottom = bottom.min(clip.map_or(i32::MAX, |clip| clip.y1));
        if right > x && bottom > y {
            screen.overlay_style(
                x as usize,
                y.max(0) as usize,
                (right - x) as usize,
                (bottom - y) as usize,
                palette.focus(),
            );
        }
    }

    if let (Some(focus), Some(caret)) = (focus, caret) {
        paint_caret(screen, tree, snapped, focus, caret, scroll);
    }
}

fn paint_caret(
    screen: &mut Screen,
    tree: &Tree,
    snapped: &SnappedLayout,
    id: NodeId,
    caret: usize,
    scroll: &ScrollView,
) {
    let Some(node) = tree.node(id) else {
        return;
    };
    if node.kind != Kind::TextBox {
        return;
    }
    let text = node.props.value.as_deref().unwrap_or("");
    let caret = caret.min(text.len());
    if !text.is_char_boundary(caret) {
        return;
    }
    let Some(block) = snapped.text.iter().find(|block| block.node == id) else {
        return;
    };
    let Some(line) = block.lines.first() else {
        return;
    };
    let advance: usize = text[..caret]
        .chars()
        .map(|ch| UnicodeWidthChar::width(ch).unwrap_or(0))
        .sum();
    let offset_x = scroll.offset_x(id);
    let x = (line.rect.x - offset_x).max(0) as usize + advance;
    let offset = scroll.offset(id);
    let y = line.rect.y - offset;
    let Some(rect) = snapped.rects.get(id.index()) else {
        return;
    };
    let clip = scroll.clip(id);
    if clip.is_some_and(|clip| !clip.contains_row(y)) {
        return;
    }
    if y < 0 {
        return;
    }
    let y = y as usize;
    let right = rect.x.max(0) as usize + rect.width.max(0) as usize;
    if x < right
        && let Some(cell) = screen.get(x, y)
    {
        screen.set(x, y, cell.with_attrs(cell.attrs | Attrs::UNDERLINE));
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

fn style_for(node: &Node, disabled: bool, palette: Palette) -> Style {
    let style = if disabled {
        palette.disabled()
    } else if node.state.selected == Some(true) {
        if matches!(node.role, Role::Tab) {
            palette.tab(true)
        } else {
            palette.selection()
        }
    } else {
        match node.role {
            Role::Tab => palette.tab(false),
            Role::Status => palette.status(),
            _ if matches!(node.kind, Kind::Heading) => palette.heading(),
            _ => palette.text(),
        }
    };
    palette.on_surface(style)
}

#[derive(Clone, Copy)]
struct LineContext {
    node_x: i32,
    node_width: i32,
    offset: i32,
    offset_x: i32,
    clip: Option<Clip>,
}

fn paint_line(
    screen: &mut Screen,
    line: &SnappedTextLine,
    text: &str,
    style: Style,
    selection: Option<(usize, usize)>,
    selection_style: Style,
    ctx: LineContext,
) {
    let LineContext {
        node_x,
        node_width,
        offset,
        offset_x,
        clip,
    } = ctx;
    let y = line.rect.y - offset;
    if y < 0 || y as usize >= screen.height() {
        return;
    }
    if clip.is_some_and(|clip| !clip.contains_row(y)) {
        return;
    }
    let x = (line.rect.x - offset_x).max(0) as usize;
    let node_right = node_x.max(0) as usize + node_width.max(0) as usize;
    let clip_right = clip.map_or(i32::MAX, |clip| clip.x1.max(0)) as usize;
    let limit = node_right.min(screen.width()).min(clip_right);
    if x >= limit {
        return;
    }
    let slice = text
        .get(line.byte_start as usize..line.byte_end as usize)
        .unwrap_or_default();
    paint_text(
        screen,
        x,
        y as usize,
        slice,
        line.byte_start as usize,
        selection,
        style,
        selection_style,
        limit - x,
    );
}

/// Paints one line, truncating at the available width with an ellipsis.
#[allow(clippy::too_many_arguments)]
fn paint_text(
    screen: &mut Screen,
    x: usize,
    y: usize,
    text: &str,
    base: usize,
    selection: Option<(usize, usize)>,
    style: Style,
    selection_style: Style,
    max_width: usize,
) {
    let limit = x + max_width;
    let mut cursor = x;
    let mut last_base = None;
    let mut truncated = false;
    let mut chars = text.char_indices().peekable();

    while let Some(&(offset, ch)) = chars.peek() {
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
        let absolute = base + offset;
        let style = if selection.is_some_and(|(start, end)| absolute >= start && absolute < end) {
            selection_style
        } else {
            style
        };
        screen.put_styled(cursor, y, ch, style);
        last_base = Some(cursor);
        cursor += width;
        chars.next();
    }

    if truncated {
        if cursor < limit {
            screen.put_ellipsis_styled(cursor, y, style);
        } else if let Some(last) = last_base {
            screen.put_ellipsis_styled(last, y, style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_truncates_with_an_ellipsis() {
        let mut screen = Screen::new(8, 1);
        paint_text(
            &mut screen,
            0,
            0,
            "abcdefghij",
            0,
            None,
            Style::NONE,
            Style::NONE,
            5,
        );
        assert_eq!(screen.text(), "abcd…   ");
    }

    #[test]
    fn an_exact_fit_has_no_ellipsis() {
        let mut screen = Screen::new(8, 1);
        paint_text(
            &mut screen,
            0,
            0,
            "abcde",
            0,
            None,
            Style::NONE,
            Style::NONE,
            5,
        );
        assert_eq!(screen.text(), "abcde   ");
    }

    #[test]
    fn a_wide_glyph_that_does_not_fit_becomes_an_ellipsis() {
        let mut screen = Screen::new(8, 1);
        paint_text(
            &mut screen,
            0,
            0,
            "a日本",
            0,
            None,
            Style::NONE,
            Style::NONE,
            2,
        );
        assert_eq!(screen.text(), "a…      ");
    }

    #[test]
    fn hard_breaks_are_skipped_inside_a_line() {
        let mut screen = Screen::new(8, 1);
        paint_text(
            &mut screen,
            0,
            0,
            "a\nb",
            0,
            None,
            Style::NONE,
            Style::NONE,
            4,
        );
        assert_eq!(screen.text(), "ab      ");
    }
}
