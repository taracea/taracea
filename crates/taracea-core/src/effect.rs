//! Effects the app asks the host to perform.

use std::fmt;

use crate::ids::NodeId;
use crate::limits::Limits;
use crate::validate::{ValidationError, validate_effects};

/// Where `scroll_to` aligns the target.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScrollAlign {
    /// Align at the start.
    Start,
    /// Center.
    Center,
    /// Align at the end.
    End,
    /// Move only as much as needed.
    Nearest,
}

impl ScrollAlign {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Nearest => "nearest",
        }
    }
}

/// A brokered operation call.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CallRequest {
    /// App-assigned correlation id.
    pub request: u32,
    /// Dotted operation name, such as `fs.list`.
    pub op: String,
    /// Opaque operation parameters.
    pub params: Vec<u8>,
}

/// A request to reveal a node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScrollRequest {
    /// Node to reveal.
    pub node: NodeId,
    /// Alignment inside the nearest scroll container.
    pub align: ScrollAlign,
}

/// A typed host-owned dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DialogRequest {
    /// Yes/No confirmation.
    Confirm {
        /// Dialog title.
        title: String,
        /// Dialog message.
        message: String,
    },
    /// Informational message with one close action.
    Message {
        /// Dialog title.
        title: String,
        /// Dialog message.
        message: String,
    },
    /// Choose an existing file.
    OpenFile {
        /// Dialog title.
        title: String,
        /// Glob filters such as `*.rs`.
        filters: Vec<String>,
    },
    /// Choose a save path.
    SaveFile {
        /// Dialog title.
        title: String,
        /// Suggested file name.
        suggested_name: String,
    },
}

/// A dialog plus its correlation id.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DialogEffect {
    /// App-assigned correlation id.
    pub request: u32,
    /// The dialog to show.
    pub dialog: DialogRequest,
}

/// A delayed result.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScheduleRequest {
    /// App-assigned correlation id.
    pub request: u32,
    /// Delay in milliseconds.
    pub after_ms: u64,
}

/// Why a correlated effect failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorCode {
    /// The embedder refused the operation.
    Denied,
    /// The host cannot perform the effect.
    NotSupported,
    /// The operation does not exist.
    NotFound,
    /// The request or payload is invalid.
    Invalid,
    /// The operation did not finish in time.
    Timeout,
    /// The user cancelled.
    Cancelled,
    /// Any other failure.
    Failed,
}

impl ErrorCode {
    /// Stable name used by diagnostics and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::NotSupported => "not-supported",
            Self::NotFound => "not-found",
            Self::Invalid => "invalid",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The result of a correlated effect.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Success with an opaque payload.
    Ok(Vec<u8>),
    /// Failure with a code and a human-readable message.
    Err {
        /// Failure code.
        code: ErrorCode,
        /// Diagnostic message.
        message: String,
    },
}

impl Outcome {
    /// A successful empty result.
    #[must_use]
    pub const fn empty() -> Self {
        Self::Ok(Vec::new())
    }

    /// A failure.
    #[must_use]
    pub fn error(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::Err {
            code,
            message: message.into(),
        }
    }
}

/// A request from the app to its host.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Call an operation through the embedder's broker.
    Call(CallRequest),
    /// Focus a node after the tree is mounted.
    Focus(NodeId),
    /// Reveal a node in its nearest scroll container.
    ScrollTo(ScrollRequest),
    /// Show a transient host message.
    Notify(String),
    /// Write text to the clipboard.
    Clipboard(String),
    /// Show a host-owned dialog.
    Dialog(DialogEffect),
    /// Deliver a result after a delay.
    Schedule(ScheduleRequest),
}

impl Effect {
    /// A brokered call.
    #[must_use]
    pub fn call(request: u32, op: impl Into<String>, params: impl Into<Vec<u8>>) -> Self {
        Self::Call(CallRequest {
            request,
            op: op.into(),
            params: params.into(),
        })
    }

    /// A focus request.
    #[must_use]
    pub const fn focus(node: NodeId) -> Self {
        Self::Focus(node)
    }

    /// A scroll-to request.
    #[must_use]
    pub const fn scroll_to(node: NodeId, align: ScrollAlign) -> Self {
        Self::ScrollTo(ScrollRequest { node, align })
    }

    /// A transient message.
    #[must_use]
    pub fn notify(text: impl Into<String>) -> Self {
        Self::Notify(text.into())
    }

    /// A clipboard write.
    #[must_use]
    pub fn clipboard(text: impl Into<String>) -> Self {
        Self::Clipboard(text.into())
    }

    /// A host-owned dialog.
    #[must_use]
    pub const fn dialog(request: u32, dialog: DialogRequest) -> Self {
        Self::Dialog(DialogEffect { request, dialog })
    }

    /// A delayed result.
    #[must_use]
    pub const fn schedule(request: u32, after_ms: u64) -> Self {
        Self::Schedule(ScheduleRequest { request, after_ms })
    }

    /// The request id, for correlated effects.
    #[must_use]
    pub const fn request(&self) -> Option<u32> {
        match self {
            Self::Call(request) => Some(request.request),
            Self::Dialog(effect) => Some(effect.request),
            Self::Schedule(request) => Some(request.request),
            Self::Focus(_) | Self::ScrollTo(_) | Self::Notify(_) | Self::Clipboard(_) => None,
        }
    }
}

/// An ordered list of effects produced by one update.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Effects(Vec<Effect>);

impl Effects {
    /// No effects.
    #[must_use]
    pub const fn none() -> Self {
        Self(Vec::new())
    }

    /// An empty list.
    #[must_use]
    pub const fn new() -> Self {
        Self::none()
    }

    /// Appends one effect.
    pub fn push(&mut self, effect: Effect) {
        self.0.push(effect);
    }

    /// Appends one effect and returns the list.
    #[must_use]
    pub fn with(mut self, effect: Effect) -> Self {
        self.0.push(effect);
        self
    }

    /// Appends several effects.
    #[must_use]
    pub fn extend<I>(mut self, effects: I) -> Self
    where
        I: IntoIterator<Item = Effect>,
    {
        self.0.extend(effects);
        self
    }

    /// Returns the effects as a slice.
    #[must_use]
    pub fn as_slice(&self) -> &[Effect] {
        &self.0
    }

    /// Number of effects.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no effects.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Consumes the list and returns the effects.
    #[must_use]
    pub fn into_vec(self) -> Vec<Effect> {
        self.0
    }

    /// Validates the effects against the V1 limits.
    ///
    /// # Errors
    ///
    /// Returns the first limit or request-id violation.
    pub fn validate(&self) -> Result<(), ValidationError> {
        self.validate_with(&Limits::default())
    }

    /// Validates the effects against custom limits.
    ///
    /// # Errors
    ///
    /// Returns the first limit or request-id violation.
    pub fn validate_with(&self, limits: &Limits) -> Result<(), ValidationError> {
        validate_effects(self.as_slice(), limits)
    }
}

impl From<Vec<Effect>> for Effects {
    fn from(effects: Vec<Effect>) -> Self {
        Self(effects)
    }
}

impl From<Effect> for Effects {
    fn from(effect: Effect) -> Self {
        Self(vec![effect])
    }
}

impl FromIterator<Effect> for Effects {
    fn from_iter<I: IntoIterator<Item = Effect>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl IntoIterator for Effects {
    type Item = Effect;
    type IntoIter = std::vec::IntoIter<Effect>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Effects {
    type Item = &'a Effect;
    type IntoIter = std::slice::Iter<'a, Effect>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_correlates_effects() {
        let effects = Effects::none()
            .with(Effect::call(1, "fs.list", b"[]".to_vec()))
            .with(Effect::focus(NodeId(2)))
            .with(Effect::schedule(3, 250));
        assert_eq!(effects.len(), 3);
        assert_eq!(effects.as_slice()[0].request(), Some(1));
        assert_eq!(effects.as_slice()[1].request(), None);
        assert_eq!(effects.as_slice()[2].request(), Some(3));
    }

    #[test]
    fn outcomes_distinguish_empty_from_error() {
        assert_eq!(Outcome::empty(), Outcome::Ok(Vec::new()));
        let outcome = Outcome::error(ErrorCode::Cancelled, "closed");
        assert!(matches!(
            outcome,
            Outcome::Err {
                code: ErrorCode::Cancelled,
                ..
            }
        ));
    }
}
