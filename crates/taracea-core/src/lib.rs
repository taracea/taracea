//! Core semantic tree, events, effects and validation for Taracea.
//!
//! An app builds an [`Element`] and flattens it into a [`Tree`]. A host
//! interprets the tree for one medium; the app never draws, measures text or
//! touches a platform handle.
//!
//! ```
//! use taracea_core::prelude::*;
//!
//! let tree = Element::new(Kind::Column)
//!     .padding(Thickness::uniform(4.0))
//!     .child(Element::new(Kind::Heading).text("Files"))
//!     .child(Element::new(Kind::Button).text("Refresh"))
//!     .build();
//!
//! assert_eq!(tree.len(), 3);
//! assert_eq!(tree.validate(), Ok(()));
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub mod app;
pub mod context;
pub mod effect;
pub mod element;
pub mod event;
pub mod ids;
pub mod limits;
pub mod props;
pub mod tree;
pub mod validate;

pub use app::{App, Update};
pub use context::{CellMetrics, ColorProfile, Context, HostFeatures, Platform, Size, Theme};
pub use effect::{
    CallRequest, DialogEffect, DialogRequest, Effect, Effects, ErrorCode, Outcome, ScheduleRequest,
    ScrollAlign, ScrollRequest,
};
pub use element::Element;
pub use event::{
    Event, EventKind, EventPayload, KeyChord, KeyCode, Modifiers, PointerEvent, PointerTransition,
};
pub use ids::NodeId;
pub use limits::Limits;
pub use props::{AxisAlignment, Basis, ContentAlignment, Overflow, Props, Thickness};
pub use tree::{Kind, Node, NodeState, Role, Tree, default_role};
pub use validate::{ValidationError, validate_effects, validate_tree, validate_update};

/// Everything an app normally needs in scope.
pub mod prelude {
    pub use crate::app::{App, Update};
    pub use crate::context::{
        CellMetrics, ColorProfile, Context, HostFeatures, Platform, Size, Theme,
    };
    pub use crate::effect::{
        CallRequest, DialogEffect, DialogRequest, Effect, Effects, ErrorCode, Outcome,
        ScheduleRequest, ScrollAlign, ScrollRequest,
    };
    pub use crate::element::Element;
    pub use crate::event::{
        Event, EventKind, EventPayload, KeyChord, KeyCode, Modifiers, PointerEvent,
        PointerTransition,
    };
    pub use crate::ids::NodeId;
    pub use crate::limits::Limits;
    pub use crate::props::{AxisAlignment, Basis, ContentAlignment, Overflow, Props, Thickness};
    pub use crate::tree::{Kind, Node, NodeState, Role, Tree, default_role};
    pub use crate::validate::{ValidationError, validate_effects, validate_tree, validate_update};
}
