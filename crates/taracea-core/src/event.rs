//! Normalized input events.
//!
//! Hosts translate platform input into these events. The app never receives a
//! raw key code, a DOM event or a terminal escape sequence unless it asks for a
//! generic [`EventKind::Key`] chord.

use std::fmt;

use crate::NodeId;

/// The kind of a normalized event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// A node was activated.
    Press,
    /// A value changed.
    Change,
    /// A form was submitted.
    Submit,
    /// A node gained focus.
    Focus,
    /// A node lost focus.
    Blur,
    /// A portable key chord, such as `ctrl+r`.
    Key,
    /// A pointer entered, moved or left.
    Pointer,
    /// The viewport changed size.
    Resize,
    /// The result of an asynchronous effect.
    Result,
}

impl EventKind {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Change => "change",
            Self::Submit => "submit",
            Self::Focus => "focus",
            Self::Blur => "blur",
            Self::Key => "key",
            Self::Pointer => "pointer",
            Self::Resize => "resize",
            Self::Result => "result",
        }
    }
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A normalized event delivered to an app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Event kind.
    pub kind: EventKind,
    /// Target node, when the event addresses one.
    pub node: Option<NodeId>,
    /// Correlation id, for [`EventKind::Result`].
    pub request: Option<u32>,
    /// Kind-specific payload. Text for `change`, a chord for `key`.
    pub payload: String,
}

impl Event {
    /// Creates an event.
    #[must_use]
    pub fn new(kind: EventKind, node: Option<NodeId>, payload: impl Into<String>) -> Self {
        Self {
            kind,
            node,
            request: None,
            payload: payload.into(),
        }
    }

    /// A node was activated.
    #[must_use]
    pub fn press(node: NodeId) -> Self {
        Self::new(EventKind::Press, Some(node), "")
    }

    /// A node's value changed.
    #[must_use]
    pub fn change(node: NodeId, value: impl Into<String>) -> Self {
        Self::new(EventKind::Change, Some(node), value)
    }

    /// A form was submitted.
    #[must_use]
    pub fn submit(node: NodeId) -> Self {
        Self::new(EventKind::Submit, Some(node), "")
    }

    /// A node gained focus.
    #[must_use]
    pub fn focus(node: NodeId) -> Self {
        Self::new(EventKind::Focus, Some(node), "")
    }

    /// A node lost focus.
    #[must_use]
    pub fn blur(node: NodeId) -> Self {
        Self::new(EventKind::Blur, Some(node), "")
    }

    /// A portable key chord, such as `ctrl+r`.
    #[must_use]
    pub fn key(chord: impl Into<String>) -> Self {
        Self::new(EventKind::Key, None, chord)
    }

    /// A pointer transition, such as `enter` or `leave`.
    #[must_use]
    pub fn pointer(node: NodeId, transition: impl Into<String>) -> Self {
        Self::new(EventKind::Pointer, Some(node), transition)
    }

    /// The viewport changed size.
    #[must_use]
    pub fn resize(width: u32, height: u32) -> Self {
        Self::new(EventKind::Resize, None, format!("{width} {height}"))
    }

    /// The result of an asynchronous effect.
    #[must_use]
    pub fn result(request: u32, payload: impl Into<String>) -> Self {
        Self {
            kind: EventKind::Result,
            node: None,
            request: Some(request),
            payload: payload.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_the_target_node() {
        let event = Event::press(NodeId(7));
        assert_eq!(event.kind, EventKind::Press);
        assert_eq!(event.node, Some(NodeId(7)));
    }

    #[test]
    fn correlates_effect_results() {
        let event = Event::result(42, "ok");
        assert_eq!(event.kind, EventKind::Result);
        assert_eq!(event.request, Some(42));
        assert_eq!(event.payload, "ok");
    }

    #[test]
    fn encodes_resize() {
        assert_eq!(Event::resize(80, 24).payload, "80 24");
    }
}
