//! The real terminal backend: raw mode, alternate screen and crossterm input.
//!
//! The renderer and focus rules live in [`crate::TuiHost`]; this module only
//! owns the TTY. It reserves the last terminal row for the status line, maps
//! crossterm key events to portable chords, redraws after every event and
//! restores the terminal when it returns or unwinds.

use std::fmt;
use std::io::{self, Write};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event as CrosstermEvent, KeyCode as TuiKeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{execute, queue};
use unicode_width::UnicodeWidthChar;

use taracea_core::prelude::*;
use taracea_host_core::Broker;

use crate::{Screen, TuiError, TuiHost};

/// Options for a terminal session.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TerminalOptions {
    /// Cell size used for the shared layout and snapping.
    pub cell: CellMetrics,
    /// The chord that ends the session.
    pub quit: KeyChord,
}

impl TerminalOptions {
    /// The default cell size and `Ctrl+Q` as the quit chord.
    #[must_use]
    pub fn new() -> Self {
        Self {
            cell: CellMetrics::new(8.0, 16.0),
            quit: KeyChord::new(KeyCode::Char('q')).with_modifiers(Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            }),
        }
    }
}

impl Default for TerminalOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a terminal session could not start or continue.
#[derive(Debug)]
pub enum TerminalError {
    /// The terminal or its input failed.
    Io(io::Error),
    /// The host rejected a tree, layout or context.
    Tui(TuiError),
    /// The terminal has no content row above the status line.
    TooSmall {
        /// Terminal width in cells.
        columns: u16,
        /// Terminal height in cells.
        rows: u16,
    },
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "terminal io: {error}"),
            Self::Tui(error) => write!(f, "terminal host: {error}"),
            Self::TooSmall { columns, rows } => {
                write!(f, "terminal is too small: {columns} x {rows}")
            }
        }
    }
}

impl std::error::Error for TerminalError {}

impl From<io::Error> for TerminalError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<TuiError> for TerminalError {
    fn from(error: TuiError) -> Self {
        Self::Tui(error)
    }
}

/// Runs an already initialized app in the current terminal.
///
/// # Errors
///
/// Returns an I/O, host or terminal-size error. The terminal is restored before
/// the error is returned.
pub fn run<A: App>(app: &mut A) -> Result<(), TerminalError> {
    run_with(app, TerminalOptions::new())
}

/// Runs an already initialized app in the current terminal.
///
/// The last row is reserved for the status line; `Context.viewport` is the
/// content area above it. Only key presses are delivered: repeat and release
/// events are ignored until text editing lands.
///
/// # Errors
///
/// Returns an I/O, host or terminal-size error. The terminal is restored before
/// the error is returned.
pub fn run_with<A: App>(app: &mut A, options: TerminalOptions) -> Result<(), TerminalError> {
    let (columns, rows) = terminal::size()?;
    if columns == 0 || rows < 2 {
        return Err(TerminalError::TooSmall { columns, rows });
    }
    let context = context_for(columns, rows, options.cell);
    let mut host = TuiHost::new(context)?;
    session(&mut host, app, options, &NoopBroker)
}

/// Runs an already initialized app with a real broker.
///
/// # Errors
///
/// Returns an I/O, host or terminal-size error. The terminal is restored before
/// the error is returned.
pub fn run_with_broker<A: App, B: Broker>(
    app: &mut A,
    broker: &B,
    options: TerminalOptions,
) -> Result<(), TerminalError> {
    let (columns, rows) = terminal::size()?;
    if columns == 0 || rows < 2 {
        return Err(TerminalError::TooSmall { columns, rows });
    }
    let context = context_for(columns, rows, options.cell);
    let mut host = TuiHost::new(context)?;
    session(&mut host, app, options, broker)
}

/// Creates and runs an app with the terminal's real context.
///
/// This is the entry point for a binary: the app's `init` sees the same viewport
/// and colour profile as every later `view` and `update`.
///
/// # Errors
///
/// Returns an I/O, host or terminal-size error. The terminal is restored before
/// the error is returned.
pub fn run_new<A: App>() -> Result<(), TerminalError> {
    run_new_with::<A>(TerminalOptions::new())
}

/// Creates and runs an app with explicit terminal options.
///
/// # Errors
///
/// Returns an I/O, host or terminal-size error. The terminal is restored before
/// the error is returned.
pub fn run_new_with<A: App>(options: TerminalOptions) -> Result<(), TerminalError> {
    let (columns, rows) = terminal::size()?;
    if columns == 0 || rows < 2 {
        return Err(TerminalError::TooSmall { columns, rows });
    }
    let mut context = context_for(columns, rows, options.cell);
    context.host_features.clipboard = osc52_enabled();
    let mut app = A::init(&context);
    let mut host = TuiHost::new(context)?;
    session(&mut host, &mut app, options, &NoopBroker)
}

/// Creates and runs an app with a real broker.
///
/// # Errors
///
/// Returns an I/O, host or terminal-size error. The terminal is restored before
/// the error is returned.
pub fn run_new_with_broker<A: App, B: Broker>(
    broker: &B,
    options: TerminalOptions,
) -> Result<(), TerminalError> {
    let (columns, rows) = terminal::size()?;
    if columns == 0 || rows < 2 {
        return Err(TerminalError::TooSmall { columns, rows });
    }
    let mut context = context_for(columns, rows, options.cell);
    context.host_features.clipboard = osc52_enabled();
    let mut app = A::init(&context);
    let mut host = TuiHost::new(context)?;
    session(&mut host, &mut app, options, broker)
}

fn session<A: App, B: Broker>(
    host: &mut TuiHost,
    app: &mut A,
    options: TerminalOptions,
    broker: &B,
) -> Result<(), TerminalError> {
    let mut stdout = io::stdout();
    let _guard = Guard::enter(&mut stdout)?;
    host.mount_with(app, broker)?;

    let mut drawn = u64::MAX;
    loop {
        if host.frame() != drawn {
            draw(&mut stdout, host.screen(), &status_line(host))?;
            drawn = host.frame();
        }
        match event::read()? {
            CrosstermEvent::Key(key) if key.kind == KeyEventKind::Press => {
                let Some(chord) = chord_from_key(key) else {
                    continue;
                };
                if chord == options.quit {
                    break;
                }
                host.dispatch_key_with(app, chord, broker)?;
                if let Some(text) = host.take_clipboard() {
                    write_osc52(&mut stdout, &text)?;
                }
            }
            CrosstermEvent::Resize(columns, rows) => {
                if columns == 0 || rows < 2 {
                    continue;
                }
                let context = context_for(columns, rows, options.cell);
                host.resize(context.viewport)?;
                host.dispatch_with(app, Event::context(), broker)?;
            }
            CrosstermEvent::Mouse(mouse) => {
                handle_mouse(host, app, broker, mouse)?;
            }
            CrosstermEvent::Paste(text) => {
                for event in host.paste(&text) {
                    host.dispatch_with(app, event, broker)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn handle_mouse<A: App, B: Broker>(
    host: &mut TuiHost,
    app: &mut A,
    broker: &B,
    mouse: MouseEvent,
) -> Result<(), TerminalError> {
    let (x, y) = pointer_position(host.cell(), mouse.column, mouse.row);
    match mouse.kind {
        MouseEventKind::Moved => {
            for event in host.pointer(x, y) {
                host.dispatch_with(app, event, broker)?;
            }
        }
        MouseEventKind::Down(MouseButton::Left) => {
            for event in host.click(x, y) {
                host.dispatch_with(app, event, broker)?;
            }
        }
        MouseEventKind::ScrollUp if mouse.modifiers.contains(KeyModifiers::SHIFT) => {
            for event in host.wheel_h(x, y, -1) {
                host.dispatch_with(app, event, broker)?;
            }
        }
        MouseEventKind::ScrollDown if mouse.modifiers.contains(KeyModifiers::SHIFT) => {
            for event in host.wheel_h(x, y, 1) {
                host.dispatch_with(app, event, broker)?;
            }
        }
        MouseEventKind::ScrollUp => {
            for event in host.wheel(x, y, -1) {
                host.dispatch_with(app, event, broker)?;
            }
        }
        MouseEventKind::ScrollDown => {
            for event in host.wheel(x, y, 1) {
                host.dispatch_with(app, event, broker)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Converts a terminal cell position to logical viewport units.
#[must_use]
pub fn pointer_position(cell: CellMetrics, column: u16, row: u16) -> (f32, f32) {
    (f32::from(column) * cell.width, f32::from(row) * cell.height)
}

/// A broker for sessions that do not configure one.
///
/// Calls fail with `NotSupported`; the host still delivers the result event so
/// the app can render the failure.
struct NoopBroker;

impl Broker for NoopBroker {
    fn call(&self, _request: &CallRequest) -> Outcome {
        Outcome::error(ErrorCode::NotSupported, "the terminal host has no broker")
    }
}

/// Whether the terminal is allowed to write OSC 52.
///
/// Terminal support cannot be probed reliably, so the host stays opt-in; the
/// contract keeps the TUI clipboard feature off until an embedder verifies it.
fn osc52_enabled() -> bool {
    std::env::var_os("TARACEA_OSC52").is_some()
}

fn write_osc52(out: &mut impl Write, text: &str) -> io::Result<()> {
    write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()))?;
    out.flush()
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = u32::from(chunk[0]);
        let second = u32::from(*chunk.get(1).unwrap_or(&0));
        let third = u32::from(*chunk.get(2).unwrap_or(&0));
        let value = (first << 16) | (second << 8) | third;
        out.push(TABLE[(value >> 18) as usize & 63] as char);
        out.push(TABLE[(value >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(value >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[value as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Builds the content context for a terminal size.
#[must_use]
pub fn context_for(columns: u16, rows: u16, cell: CellMetrics) -> Context {
    let content_rows = rows.saturating_sub(1);
    let mut context = Context::new(
        Platform::Tui,
        Size::new(
            f32::from(columns) * cell.width,
            f32::from(content_rows) * cell.height,
        ),
    );
    context.cell = Some(cell);
    context.color = detect_color_profile();
    context
}

/// Returns the semantic status line for the focused node.
#[must_use]
pub fn status_line(host: &TuiHost) -> String {
    let Some(node) = host
        .focused()
        .and_then(|id| host.tree().and_then(|tree| tree.node(id)))
    else {
        return "taracea".to_owned();
    };
    let label = node
        .props
        .label
        .as_deref()
        .or(node.props.text.as_deref())
        .or(node.props.value.as_deref())
        .unwrap_or_default();
    if label.is_empty() {
        node.role.as_str().to_owned()
    } else {
        format!("{}  {label}", node.role.as_str())
    }
}

fn detect_color_profile() -> ColorProfile {
    if std::env::var_os("NO_COLOR").is_some() {
        return ColorProfile::Mono;
    }
    let colorterm = std::env::var("COLORTERM").unwrap_or_default();
    if colorterm.eq_ignore_ascii_case("truecolor") || colorterm.eq_ignore_ascii_case("24bit") {
        return ColorProfile::Truecolor;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    if term.contains("256color") {
        ColorProfile::Ansi256
    } else {
        ColorProfile::Ansi16
    }
}

fn draw(out: &mut impl Write, screen: &Screen, status: &str) -> io::Result<()> {
    out.write_all(screen.to_ansi().as_bytes())?;
    queue!(
        out,
        crossterm::cursor::MoveTo(0, u16::try_from(screen.height()).unwrap_or(u16::MAX)),
        crossterm::style::SetAttribute(crossterm::style::Attribute::Reverse),
        crossterm::style::Print(fit_status(status, screen.width())),
        crossterm::style::SetAttribute(crossterm::style::Attribute::Reset),
        crossterm::terminal::Clear(crossterm::terminal::ClearType::UntilNewLine),
    )?;
    out.flush()
}

/// Fits a status string to exactly `width` cells, truncating without splitting
/// a wide glyph.
fn fit_status(status: &str, width: usize) -> String {
    let mut out = String::with_capacity(width);
    let mut used = 0;
    for ch in status.chars() {
        let ch = if ch.is_control() { ' ' } else { ch };
        let advance = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + advance > width {
            break;
        }
        out.push(ch);
        used += advance;
    }
    for _ in used..width {
        out.push(' ');
    }
    out
}

/// Maps a crossterm key to a portable chord, or `None` for a modifier-only or
/// unsupported key.
#[must_use]
pub fn chord_from_key(key: KeyEvent) -> Option<KeyChord> {
    let mut shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let code = match key.code {
        TuiKeyCode::Backspace => KeyCode::Backspace,
        TuiKeyCode::Enter => KeyCode::Enter,
        TuiKeyCode::Left => KeyCode::Left,
        TuiKeyCode::Right => KeyCode::Right,
        TuiKeyCode::Up => KeyCode::Up,
        TuiKeyCode::Down => KeyCode::Down,
        TuiKeyCode::Home => KeyCode::Home,
        TuiKeyCode::End => KeyCode::End,
        TuiKeyCode::PageUp => KeyCode::PageUp,
        TuiKeyCode::PageDown => KeyCode::PageDown,
        TuiKeyCode::Tab => KeyCode::Tab,
        TuiKeyCode::BackTab => {
            shift = true;
            KeyCode::Tab
        }
        TuiKeyCode::Delete => KeyCode::Delete,
        TuiKeyCode::Insert => KeyCode::Insert,
        TuiKeyCode::F(n) => KeyCode::F(n),
        TuiKeyCode::Char(' ') => KeyCode::Space,
        TuiKeyCode::Char(c) if !c.is_control() => KeyCode::Char(c),
        TuiKeyCode::Esc => KeyCode::Escape,
        _ => return None,
    };
    Some(KeyChord {
        code,
        modifiers: Modifiers {
            ctrl: key.modifiers.contains(KeyModifiers::CONTROL),
            alt: key.modifiers.contains(KeyModifiers::ALT),
            shift,
            meta: key.modifiers.contains(KeyModifiers::SUPER)
                || key.modifiers.contains(KeyModifiers::META)
                || key.modifiers.contains(KeyModifiers::HYPER),
        },
    })
}

struct Guard {
    active: bool,
}

impl Guard {
    fn enter(out: &mut impl Write) -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        if let Err(error) = execute!(
            out,
            EnterAlternateScreen,
            Hide,
            EnableMouseCapture,
            EnableBracketedPaste
        ) {
            let _ = terminal::disable_raw_mode();
            return Err(error);
        }
        Ok(Self { active: true })
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        let _ = terminal::disable_raw_mode();
        let mut out = io::stdout();
        let _ = execute!(
            out,
            Show,
            LeaveAlternateScreen,
            DisableMouseCapture,
            DisableBracketedPaste
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_printable_and_named_keys() {
        let chord = chord_from_key(KeyEvent::new(TuiKeyCode::Char('x'), KeyModifiers::CONTROL))
            .expect("mapped");
        assert_eq!(chord.code, KeyCode::Char('x'));
        assert!(chord.modifiers.ctrl);

        let chord = chord_from_key(KeyEvent::new(TuiKeyCode::BackTab, KeyModifiers::SHIFT))
            .expect("mapped");
        assert_eq!(chord.code, KeyCode::Tab);
        assert!(chord.modifiers.shift);

        assert!(chord_from_key(KeyEvent::new(TuiKeyCode::Null, KeyModifiers::NONE)).is_none());
    }

    #[test]
    fn status_is_padded_to_the_exact_width() {
        assert_eq!(fit_status("abc", 5), "abc  ");
        assert_eq!(fit_status("abcdef", 4), "abcd");
        assert_eq!(fit_status("日本", 3), "日 ");
        assert_eq!(fit_status("日本語", 4), "日本");
        assert_eq!(fit_status("a\nb", 4), "a b ");
    }

    #[test]
    fn cell_positions_map_to_logical_units() {
        let (x, y) = pointer_position(CellMetrics::new(8.0, 16.0), 3, 2);
        assert_eq!((x, y), (24.0, 32.0));
    }

    #[test]
    fn osc52_encodes_the_clipboard_as_base64() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"hola"), "aG9sYQ==");

        let mut out = Vec::new();
        write_osc52(&mut out, "hola").unwrap();
        assert_eq!(out, b"\x1b]52;c;aG9sYQ==\x07");
    }

    #[test]
    fn a_frame_ends_with_the_status_row() {
        let screen = Screen::new(4, 2);
        let mut out = Vec::new();
        draw(&mut out, &screen, "ok").unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("ok"));
        assert!(text.contains("\x1b[3;1H"));
        assert!(text.ends_with("\x1b[0m\x1b[K"));
    }
}
