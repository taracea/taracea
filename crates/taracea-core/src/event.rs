//! Normalized input events.

use std::fmt;

use crate::effect::Outcome;
use crate::ids::NodeId;

/// A portable key, independent of the platform key code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyCode {
    /// A printable Unicode scalar.
    Char(char),
    /// A function key, `1..=24`.
    F(u8),
    /// Enter/Return.
    Enter,
    /// Escape.
    Escape,
    /// Tab.
    Tab,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Insert.
    Insert,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Space.
    Space,
}

impl KeyCode {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Char(_) => "char",
            Self::F(_) => "f",
            Self::Enter => "enter",
            Self::Escape => "escape",
            Self::Tab => "tab",
            Self::Backspace => "backspace",
            Self::Delete => "delete",
            Self::Insert => "insert",
            Self::Home => "home",
            Self::End => "end",
            Self::PageUp => "pageup",
            Self::PageDown => "pagedown",
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
            Self::Space => "space",
        }
    }
}

/// Modifier keys held during a chord.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Modifiers {
    /// Control.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// Command on macOS, Windows/Super elsewhere.
    pub meta: bool,
}

impl Modifiers {
    /// No modifier.
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        meta: false,
    };

    /// Whether no modifier is held.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        !(self.ctrl || self.alt || self.shift || self.meta)
    }
}

/// A key plus its modifiers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KeyChord {
    /// The key.
    pub code: KeyCode,
    /// Held modifiers.
    pub modifiers: Modifiers,
}

impl KeyChord {
    /// A chord with no modifiers.
    #[must_use]
    pub const fn new(code: KeyCode) -> Self {
        Self {
            code,
            modifiers: Modifiers::NONE,
        }
    }

    /// Replaces the modifiers.
    #[must_use]
    pub const fn with_modifiers(mut self, modifiers: Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (held, name) in [
            (self.modifiers.ctrl, "ctrl"),
            (self.modifiers.alt, "alt"),
            (self.modifiers.shift, "shift"),
            (self.modifiers.meta, "meta"),
        ] {
            if held {
                if !first {
                    f.write_str("+")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        if !first {
            f.write_str("+")?;
        }
        match self.code {
            KeyCode::Char(c) => write!(f, "{c}"),
            KeyCode::F(n) => write!(f, "f{n}"),
            other => f.write_str(other.as_str()),
        }
    }
}

/// A pointer transition.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerTransition {
    /// The pointer entered the node.
    Enter,
    /// The pointer left the node.
    Leave,
    /// The pointer moved inside the node.
    Move,
}

impl PointerTransition {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Leave => "leave",
            Self::Move => "move",
        }
    }
}

/// A pointer position in logical viewport coordinates.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerEvent {
    /// The transition.
    pub transition: PointerTransition,
    /// X in logical units.
    pub x: f32,
    /// Y in logical units.
    pub y: f32,
}

/// The kind of a normalized event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind {
    /// A button, tab or focusable node was activated.
    Activate,
    /// A text input value was committed.
    Change,
    /// Enter was pressed in a text input.
    Submit,
    /// A node gained focus.
    Focus,
    /// A node lost focus.
    Blur,
    /// A portable chord the host did not consume.
    Key,
    /// A pointer transition.
    Pointer,
    /// The context changed.
    Context,
    /// An asynchronous effect completed.
    Result,
}

impl EventKind {
    /// Stable name used by hosts and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "activate",
            Self::Change => "change",
            Self::Submit => "submit",
            Self::Focus => "focus",
            Self::Blur => "blur",
            Self::Key => "key",
            Self::Pointer => "pointer",
            Self::Context => "context",
            Self::Result => "result",
        }
    }
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The typed payload of an event.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum EventPayload {
    /// No payload.
    #[default]
    None,
    /// The full text of a text input.
    Text(String),
    /// A portable chord.
    Key(KeyChord),
    /// A pointer transition.
    Pointer(PointerEvent),
    /// The result of an asynchronous effect.
    Result(Outcome),
}

/// A normalized event delivered to an app.
#[derive(Clone, PartialEq, Debug)]
pub struct Event {
    /// Event kind.
    pub kind: EventKind,
    /// Target node in the most recent tree, when any.
    pub node: Option<NodeId>,
    /// Echo of the target node's key.
    pub key: Option<u64>,
    /// Echo of the target node's action.
    pub action: Option<u32>,
    /// Correlation id for results.
    pub request: Option<u32>,
    /// Kind-specific payload.
    pub payload: EventPayload,
}

impl Event {
    /// Creates an event with no target, request or payload.
    #[must_use]
    pub const fn new(kind: EventKind) -> Self {
        Self {
            kind,
            node: None,
            key: None,
            action: None,
            request: None,
            payload: EventPayload::None,
        }
    }

    /// Sets the target node.
    #[must_use]
    pub const fn with_node(mut self, node: NodeId) -> Self {
        self.node = Some(node);
        self
    }

    /// Sets the target key.
    #[must_use]
    pub const fn with_key(mut self, key: u64) -> Self {
        self.key = Some(key);
        self
    }

    /// Sets the target action.
    #[must_use]
    pub const fn with_action(mut self, action: u32) -> Self {
        self.action = Some(action);
        self
    }

    /// Sets the request id.
    #[must_use]
    pub const fn with_request(mut self, request: u32) -> Self {
        self.request = Some(request);
        self
    }

    /// Sets the payload.
    #[must_use]
    pub fn with_payload(mut self, payload: EventPayload) -> Self {
        self.payload = payload;
        self
    }

    /// A node was activated.
    #[must_use]
    pub fn activate(node: NodeId) -> Self {
        Self::new(EventKind::Activate).with_node(node)
    }

    /// A text input value was committed.
    #[must_use]
    pub fn change(node: NodeId, text: impl Into<String>) -> Self {
        Self::new(EventKind::Change)
            .with_node(node)
            .with_payload(EventPayload::Text(text.into()))
    }

    /// Enter was pressed in a text input.
    #[must_use]
    pub fn submit(node: NodeId, text: impl Into<String>) -> Self {
        Self::new(EventKind::Submit)
            .with_node(node)
            .with_payload(EventPayload::Text(text.into()))
    }

    /// A node gained focus.
    #[must_use]
    pub fn focus(node: NodeId) -> Self {
        Self::new(EventKind::Focus).with_node(node)
    }

    /// A node lost focus.
    #[must_use]
    pub fn blur(node: NodeId) -> Self {
        Self::new(EventKind::Blur).with_node(node)
    }

    /// A portable chord.
    #[must_use]
    pub fn key(node: Option<NodeId>, chord: KeyChord) -> Self {
        let mut event = Self::new(EventKind::Key).with_payload(EventPayload::Key(chord));
        if let Some(node) = node {
            event = event.with_node(node);
        }
        event
    }

    /// A pointer transition.
    #[must_use]
    pub fn pointer(node: NodeId, pointer: PointerEvent) -> Self {
        Self::new(EventKind::Pointer)
            .with_node(node)
            .with_payload(EventPayload::Pointer(pointer))
    }

    /// The context changed.
    #[must_use]
    pub const fn context() -> Self {
        Self::new(EventKind::Context)
    }

    /// An asynchronous effect completed.
    #[must_use]
    pub fn result(request: u32, outcome: Outcome) -> Self {
        Self::new(EventKind::Result)
            .with_request(request)
            .with_payload(EventPayload::Result(outcome))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::ErrorCode;

    #[test]
    fn chords_render_canonically() {
        let chord = KeyChord::new(KeyCode::Char('k')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        assert_eq!(chord.to_string(), "ctrl+k");
    }

    #[test]
    fn activation_echoes_key_and_action() {
        let event = Event::activate(NodeId(3)).with_key(42).with_action(7);
        assert_eq!(event.kind, EventKind::Activate);
        assert_eq!(event.node, Some(NodeId(3)));
        assert_eq!(event.key, Some(42));
        assert_eq!(event.action, Some(7));
    }

    #[test]
    fn results_are_correlated() {
        let event = Event::result(
            9,
            Outcome::Err {
                code: ErrorCode::Timeout,
                message: "late".to_owned(),
            },
        );
        assert_eq!(event.request, Some(9));
        assert!(matches!(event.payload, EventPayload::Result(_)));
    }
}
