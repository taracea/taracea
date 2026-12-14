//! A fixed grid of terminal cells.
//!
//! The grid owns its cells and is reused between frames, so painting a frame
//! does not allocate per cell. A wide character occupies its own cell and marks
//! the cell to its right as a continuation; the continuation holds no glyph.

use std::fmt::Write as _;

use unicode_width::UnicodeWidthChar;

/// Cell attributes the terminal can express without a colour palette.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Attrs(u8);

impl Attrs {
    /// No attributes.
    pub const NONE: Self = Self(0);
    /// Bold text.
    pub const BOLD: Self = Self(1 << 0);
    /// Dim or faint text.
    pub const DIM: Self = Self(1 << 1);
    /// Italic text.
    pub const ITALIC: Self = Self(1 << 2);
    /// Underlined text.
    pub const UNDERLINE: Self = Self(1 << 3);
    /// Reverse foreground and background.
    pub const REVERSE: Self = Self(1 << 4);

    /// Returns the union of two attribute sets.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether this set contains every attribute in `other`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether no attribute is set.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl std::ops::BitOr for Attrs {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl std::ops::BitOrAssign for Attrs {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

/// One terminal color.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Color {
    /// The terminal's default foreground or background.
    #[default]
    Default,
    /// A 256-color palette index; `0..=15` are the ANSI colors.
    Indexed(u8),
    /// A 24-bit color.
    Rgb(u8, u8, u8),
}

impl Color {
    /// Returns a palette index.
    #[must_use]
    pub const fn indexed(index: u8) -> Self {
        Self::Indexed(index)
    }

    /// Returns a 24-bit color.
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self::Rgb(red, green, blue)
    }

    /// Whether this is the terminal default.
    #[must_use]
    pub const fn is_default(self) -> bool {
        matches!(self, Self::Default)
    }
}

/// Text attributes plus foreground and background colors.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    /// Foreground color.
    pub fg: Color,
    /// Background color.
    pub bg: Color,
    /// Text attributes.
    pub attrs: Attrs,
}

impl Style {
    /// No attributes and default colors.
    pub const NONE: Self = Self {
        fg: Color::Default,
        bg: Color::Default,
        attrs: Attrs::NONE,
    };

    /// A style with attributes and default colors.
    #[must_use]
    pub const fn new(attrs: Attrs) -> Self {
        Self {
            fg: Color::Default,
            bg: Color::Default,
            attrs,
        }
    }

    /// A style with a foreground color.
    #[must_use]
    pub const fn foreground(fg: Color) -> Self {
        Self {
            fg,
            bg: Color::Default,
            attrs: Attrs::NONE,
        }
    }

    /// A style with foreground and background colors.
    #[must_use]
    pub const fn colors(fg: Color, bg: Color) -> Self {
        Self {
            fg,
            bg,
            attrs: Attrs::NONE,
        }
    }

    /// Replaces the attributes.
    #[must_use]
    pub const fn with_attrs(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    /// Replaces the background color.
    #[must_use]
    pub const fn with_bg(mut self, bg: Color) -> Self {
        self.bg = bg;
        self
    }
}

/// One cell: a glyph plus a style.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    /// The glyph to paint. `'\0'` marks the right half of a wide glyph.
    pub ch: char,
    /// Cell attributes.
    pub attrs: Attrs,
    /// Foreground color.
    pub fg: Color,
    /// Background color.
    pub bg: Color,
}

impl Cell {
    /// The continuation cell to the right of a wide glyph.
    pub const CONTINUATION: Self = Self {
        ch: '\0',
        attrs: Attrs::NONE,
        fg: Color::Default,
        bg: Color::Default,
    };

    /// Creates a cell with no attributes.
    #[must_use]
    pub const fn new(ch: char) -> Self {
        Self {
            ch,
            attrs: Attrs::NONE,
            fg: Color::Default,
            bg: Color::Default,
        }
    }

    /// A blank cell with the given attributes.
    #[must_use]
    pub const fn blank(attrs: Attrs) -> Self {
        Self {
            ch: ' ',
            attrs,
            fg: Color::Default,
            bg: Color::Default,
        }
    }

    /// A blank cell with the given style.
    #[must_use]
    pub const fn blank_styled(style: Style) -> Self {
        Self {
            ch: ' ',
            attrs: style.attrs,
            fg: style.fg,
            bg: style.bg,
        }
    }

    /// Whether this cell is the right half of a wide glyph.
    #[must_use]
    pub const fn is_continuation(self) -> bool {
        self.ch == '\0'
    }

    /// Returns the cell with different attributes.
    #[must_use]
    pub const fn with_attrs(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    /// Returns the cell with a complete style.
    #[must_use]
    pub const fn with_style(mut self, style: Style) -> Self {
        self.attrs = style.attrs;
        self.fg = style.fg;
        self.bg = style.bg;
        self
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self::new(' ')
    }
}

/// A rectangular cell buffer.
#[derive(Clone, Debug)]
pub struct Screen {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

impl Screen {
    /// Creates a blank screen.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width * height],
        }
    }

    /// Screen width in cells.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Screen height in cells.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Clears every cell to a space with no attributes.
    pub fn clear(&mut self) {
        self.cells.fill(Cell::default());
    }

    /// Returns the cell at a position, if it is inside the screen.
    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> Option<Cell> {
        (x < self.width && y < self.height).then(|| self.cells[y * self.width + x])
    }

    /// Sets one cell. Out-of-bounds writes are ignored.
    pub fn set(&mut self, x: usize, y: usize, cell: Cell) {
        if x < self.width && y < self.height {
            self.cells[y * self.width + x] = cell;
        }
    }

    /// Writes one glyph and returns the number of columns it consumed.
    ///
    /// A wide glyph marks the next cell as a continuation. A wide glyph that
    /// cannot fit is replaced by a space; callers that need an ellipsis compute
    /// the available width first.
    pub fn put(&mut self, x: usize, y: usize, ch: char, attrs: Attrs) -> usize {
        self.put_styled(x, y, ch, Style::new(attrs))
    }

    /// Writes one styled glyph and returns the number of columns it consumed.
    pub fn put_styled(&mut self, x: usize, y: usize, ch: char, style: Style) -> usize {
        if x >= self.width || y >= self.height {
            return 0;
        }
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width == 0 {
            return 0;
        }
        if width == 1 {
            self.set(x, y, Cell::new(ch).with_style(style));
            return 1;
        }
        if x + 1 >= self.width {
            self.set(x, y, Cell::blank_styled(style));
            return 1;
        }
        self.set(x, y, Cell::new(ch).with_style(style));
        self.set(x + 1, y, Cell::CONTINUATION.with_style(style));
        2
    }

    /// Replaces the glyph at `x` with an ellipsis, repairing a wide glyph.
    ///
    /// If `x` points at a continuation cell, the wide glyph to its left is
    /// replaced instead, so the result is always one clean ellipsis cell.
    pub fn put_ellipsis(&mut self, x: usize, y: usize, attrs: Attrs) {
        self.put_ellipsis_styled(x, y, Style::new(attrs));
    }

    /// Replaces the glyph at `x` with a styled ellipsis.
    pub fn put_ellipsis_styled(&mut self, x: usize, y: usize, style: Style) {
        if x >= self.width || y >= self.height {
            return;
        }
        let start = if self.cells[y * self.width + x].is_continuation() && x > 0 {
            x - 1
        } else {
            x
        };
        self.set(start, y, Cell::new('…').with_style(style));
        if start + 1 < self.width && self.cells[y * self.width + start + 1].is_continuation() {
            self.set(start + 1, y, Cell::blank_styled(style));
        }
    }

    /// Fills the whole screen with a style.
    pub fn fill(&mut self, style: Style) {
        self.cells.fill(Cell::blank_styled(style));
    }

    /// Adds attributes to every cell in a rectangle.
    pub fn style_rect(&mut self, x: usize, y: usize, width: usize, height: usize, attrs: Attrs) {
        self.overlay_style(
            x,
            y,
            width,
            height,
            Style {
                attrs,
                ..Style::NONE
            },
        );
    }

    /// Overlays a style on a rectangle.
    ///
    /// Attributes are added to the existing ones; non-default colors replace
    /// the cell colors. This preserves bold and underline inside a focus ring.
    pub fn overlay_style(&mut self, x: usize, y: usize, width: usize, height: usize, style: Style) {
        let right = x.saturating_add(width).min(self.width);
        let bottom = y.saturating_add(height).min(self.height);
        for row in y.min(self.height)..bottom {
            for column in x.min(self.width)..right {
                let cell = &mut self.cells[row * self.width + column];
                cell.attrs |= style.attrs;
                if !style.fg.is_default() {
                    cell.fg = style.fg;
                }
                if !style.bg.is_default() {
                    cell.bg = style.bg;
                }
            }
        }
    }

    /// Renders the screen as plain rows separated by `\n`.
    ///
    /// A wide glyph keeps its column width by emitting a space for the
    /// continuation cell. There is no trailing newline.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::with_capacity((self.width + 1) * self.height);
        for row in 0..self.height {
            if row > 0 {
                out.push('\n');
            }
            for column in 0..self.width {
                let cell = self.cells[row * self.width + column];
                out.push(if cell.is_continuation() { ' ' } else { cell.ch });
            }
        }
        out
    }

    /// Renders one committed frame with ANSI control sequences.
    ///
    /// The frame starts with a cursor-home sequence and positions every row
    /// explicitly, so it does not depend on automatic wrapping. Attributes and
    /// colors use SGR codes and each frame ends with a reset.
    #[must_use]
    pub fn to_ansi(&self) -> String {
        let mut out = String::with_capacity(self.cells.len() * 2 + 16);
        out.push_str("\x1b[H");
        let mut current = Style::NONE;
        for row in 0..self.height {
            if row > 0 {
                let _ = write!(out, "\x1b[{};1H", row + 1);
            }
            for column in 0..self.width {
                let cell = self.cells[row * self.width + column];
                let style = Style {
                    fg: cell.fg,
                    bg: cell.bg,
                    attrs: cell.attrs,
                };
                if style != current {
                    out.push_str("\x1b[0m");
                    push_sgr(&mut out, style);
                    current = style;
                }
                if !cell.is_continuation() {
                    out.push(cell.ch);
                }
            }
        }
        out.push_str("\x1b[0m");
        out
    }
}

fn push_sgr(out: &mut String, style: Style) {
    for (flag, code) in [
        (Attrs::BOLD, 1),
        (Attrs::DIM, 2),
        (Attrs::ITALIC, 3),
        (Attrs::UNDERLINE, 4),
        (Attrs::REVERSE, 7),
    ] {
        if style.attrs.contains(flag) {
            let _ = write!(out, "\x1b[{code}m");
        }
    }
    match style.fg {
        Color::Default => {}
        Color::Indexed(index) => push_indexed(out, index, true),
        Color::Rgb(red, green, blue) => {
            let _ = write!(out, "\x1b[38;2;{red};{green};{blue}m");
        }
    }
    match style.bg {
        Color::Default => {}
        Color::Indexed(index) => push_indexed(out, index, false),
        Color::Rgb(red, green, blue) => {
            let _ = write!(out, "\x1b[48;2;{red};{green};{blue}m");
        }
    }
}

/// Emits the compact SGR form for the 16 standard colors and the extended form
/// for higher palette indices, so a 16-color terminal never sees `38;5`.
fn push_indexed(out: &mut String, index: u8, foreground: bool) {
    match index {
        0..=7 => {
            let base = if foreground { 30 } else { 40 };
            let _ = write!(out, "\x1b[{}m", base + u16::from(index));
        }
        8..=15 => {
            let base = if foreground { 90 } else { 100 };
            let _ = write!(out, "\x1b[{}m", base + u16::from(index - 8));
        }
        _ => {
            let code = if foreground { 38 } else { 48 };
            let _ = write!(out, "\x1b[{code};5;{index}m");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_glyphs_use_a_continuation_cell() {
        let mut screen = Screen::new(4, 1);
        assert_eq!(screen.put(0, 0, '日', Attrs::NONE), 2);
        assert_eq!(screen.get(0, 0).unwrap().ch, '日');
        assert!(screen.get(1, 0).unwrap().is_continuation());
        assert_eq!(screen.text(), "日   ");
    }

    #[test]
    fn a_wide_glyph_at_the_edge_becomes_a_space() {
        let mut screen = Screen::new(1, 1);
        assert_eq!(screen.put(0, 0, '日', Attrs::BOLD), 1);
        assert_eq!(screen.get(0, 0).unwrap().ch, ' ');
        assert!(screen.get(0, 0).unwrap().attrs.contains(Attrs::BOLD));
    }

    #[test]
    fn ellipsis_repairs_a_wide_glyph() {
        let mut screen = Screen::new(4, 1);
        screen.put(0, 0, '日', Attrs::NONE);
        screen.put_ellipsis(1, 0, Attrs::UNDERLINE);
        assert_eq!(screen.get(0, 0).unwrap().ch, '…');
        assert_eq!(screen.get(1, 0).unwrap().ch, ' ');
        assert_eq!(screen.text(), "…   ");
    }

    #[test]
    fn style_rect_clips_to_the_screen() {
        let mut screen = Screen::new(3, 2);
        screen.style_rect(1, 1, 10, 10, Attrs::REVERSE);
        assert_eq!(screen.get(0, 1).unwrap().attrs, Attrs::NONE);
        assert_eq!(screen.get(2, 1).unwrap().attrs, Attrs::REVERSE);
    }

    #[test]
    fn ansi_resets_between_runs_and_rows() {
        let mut screen = Screen::new(2, 2);
        screen.put(0, 0, 'a', Attrs::BOLD);
        screen.put(0, 1, 'b', Attrs::REVERSE);
        let ansi = screen.to_ansi();
        assert!(ansi.starts_with("\x1b[H"));
        assert!(ansi.contains("\x1b[1m"));
        assert!(ansi.contains("\x1b[7m"));
        assert!(ansi.ends_with("\x1b[0m"));
    }

    #[test]
    fn indexed_and_rgb_colors_emit_sgr() {
        let mut screen = Screen::new(3, 1);
        screen.put_styled(
            0,
            0,
            'a',
            Style::colors(Color::Indexed(4), Color::Indexed(0)),
        );
        screen.put_styled(
            1,
            0,
            'b',
            Style::colors(Color::Indexed(200), Color::Default),
        );
        screen.put_styled(
            2,
            0,
            'c',
            Style::colors(Color::Rgb(1, 2, 3), Color::Rgb(4, 5, 6)),
        );
        let ansi = screen.to_ansi();
        assert!(ansi.contains("\x1b[34m"));
        assert!(ansi.contains("\x1b[40m"));
        assert!(ansi.contains("\x1b[38;5;200m"));
        assert!(ansi.contains("\x1b[38;2;1;2;3m"));
        assert!(ansi.contains("\x1b[48;2;4;5;6m"));
    }

    #[test]
    fn bright_indexed_colors_use_the_bright_sgr_form() {
        let mut screen = Screen::new(1, 1);
        screen.put_styled(
            0,
            0,
            'a',
            Style::colors(Color::Indexed(12), Color::Indexed(9)),
        );
        let ansi = screen.to_ansi();
        assert!(ansi.contains("\x1b[94m"));
        assert!(ansi.contains("\x1b[101m"));
    }

    #[test]
    fn overlay_style_keeps_existing_attributes() {
        let mut screen = Screen::new(1, 1);
        screen.put(0, 0, 'a', Attrs::BOLD);
        screen.overlay_style(
            0,
            0,
            1,
            1,
            Style::colors(Color::Indexed(1), Color::Indexed(2)).with_attrs(Attrs::UNDERLINE),
        );
        let cell = screen.get(0, 0).unwrap();
        assert!(cell.attrs.contains(Attrs::BOLD));
        assert!(cell.attrs.contains(Attrs::UNDERLINE));
        assert_eq!(cell.fg, Color::Indexed(1));
        assert_eq!(cell.bg, Color::Indexed(2));
    }

    #[test]
    fn fill_sets_the_background() {
        let mut screen = Screen::new(2, 1);
        screen.fill(Style::colors(Color::Default, Color::Indexed(234)));
        assert_eq!(screen.get(0, 0).unwrap().bg, Color::Indexed(234));
        assert_eq!(screen.get(1, 0).unwrap().ch, ' ');
    }
}
