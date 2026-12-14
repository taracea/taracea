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

/// One cell: a glyph plus attributes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    /// The glyph to paint. `'\0'` marks the right half of a wide glyph.
    pub ch: char,
    /// Cell attributes.
    pub attrs: Attrs,
}

impl Cell {
    /// The continuation cell to the right of a wide glyph.
    pub const CONTINUATION: Self = Self {
        ch: '\0',
        attrs: Attrs::NONE,
    };

    /// Creates a cell with no attributes.
    #[must_use]
    pub const fn new(ch: char) -> Self {
        Self {
            ch,
            attrs: Attrs::NONE,
        }
    }

    /// A blank cell with the given attributes.
    #[must_use]
    pub const fn blank(attrs: Attrs) -> Self {
        Self { ch: ' ', attrs }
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
        if x >= self.width || y >= self.height {
            return 0;
        }
        let width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width == 0 {
            return 0;
        }
        if width == 1 {
            self.set(x, y, Cell::new(ch).with_attrs(attrs));
            return 1;
        }
        if x + 1 >= self.width {
            self.set(x, y, Cell::blank(attrs));
            return 1;
        }
        self.set(x, y, Cell::new(ch).with_attrs(attrs));
        self.set(x + 1, y, Cell::CONTINUATION.with_attrs(attrs));
        2
    }

    /// Replaces the glyph at `x` with an ellipsis, repairing a wide glyph.
    ///
    /// If `x` points at a continuation cell, the wide glyph to its left is
    /// replaced instead, so the result is always one clean ellipsis cell.
    pub fn put_ellipsis(&mut self, x: usize, y: usize, attrs: Attrs) {
        if x >= self.width || y >= self.height {
            return;
        }
        let start = if self.cells[y * self.width + x].is_continuation() && x > 0 {
            x - 1
        } else {
            x
        };
        self.set(start, y, Cell::new('…').with_attrs(attrs));
        if start + 1 < self.width && self.cells[y * self.width + start + 1].is_continuation() {
            self.set(start + 1, y, Cell::blank(attrs));
        }
    }

    /// Adds attributes to every cell in a rectangle.
    pub fn style_rect(&mut self, x: usize, y: usize, width: usize, height: usize, attrs: Attrs) {
        let right = x.saturating_add(width).min(self.width);
        let bottom = y.saturating_add(height).min(self.height);
        for row in y.min(self.height)..bottom {
            for column in x.min(self.width)..right {
                let cell = &mut self.cells[row * self.width + column];
                cell.attrs |= attrs;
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
    /// explicitly, so it does not depend on automatic wrapping. Attributes use
    /// SGR codes and each frame ends with a reset. Colours arrive with the
    /// palette work; this renderer only emits attributes today.
    #[must_use]
    pub fn to_ansi(&self) -> String {
        let mut out = String::with_capacity(self.cells.len() * 2 + 16);
        out.push_str("\x1b[H");
        let mut current = Attrs::NONE;
        for row in 0..self.height {
            if row > 0 {
                let _ = write!(out, "\x1b[{};1H", row + 1);
            }
            for column in 0..self.width {
                let cell = self.cells[row * self.width + column];
                if cell.attrs != current {
                    out.push_str("\x1b[0m");
                    push_sgr(&mut out, cell.attrs);
                    current = cell.attrs;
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

fn push_sgr(out: &mut String, attrs: Attrs) {
    for (flag, code) in [
        (Attrs::BOLD, 1),
        (Attrs::DIM, 2),
        (Attrs::ITALIC, 3),
        (Attrs::UNDERLINE, 4),
        (Attrs::REVERSE, 7),
    ] {
        if attrs.contains(flag) {
            let _ = write!(out, "\x1b[{code}m");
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
}
