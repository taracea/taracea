//! Core primitives of the Taracea UI framework.
//!
//! An app builds a semantic [`Tree`] from an [`Element`]; a host interprets that
//! tree into terminal cells, DOM nodes or native windows. The app never draws and
//! never measures text, which is what keeps one geometry across three media.
//!
//! ```
//! use taracea_core::prelude::*;
//!
//! let tree = Column::new()
//!     .padding(4.0)
//!     .gap(2.0)
//!     .child(Text::heading("Files"))
//!     .child(Button::new("Refresh"))
//!     .build();
//!
//! assert_eq!(tree.len(), 3);
//! assert_eq!(tree.validate(), Ok(()));
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub mod app;
pub mod effect;
pub mod event;
pub mod tree;

pub use app::{App, Capabilities, Context, Platform, Theme, Update};
pub use effect::{Effect, Effects};
pub use event::{Event, EventKind};
pub use tree::{
    Button, Column, Element, Kind, Node, NodeId, Props, Role, Row, Spacer, Table, Tabs, Text,
    TextInput, Tree, TreeError, View,
};

/// Everything an app needs in scope.
pub mod prelude {
    pub use crate::app::{App, Capabilities, Context, Platform, Theme, Update};
    pub use crate::effect::{Effect, Effects};
    pub use crate::event::{Event, EventKind};
    pub use crate::tree::{
        Button, Column, Element, Kind, Node, NodeId, Props, Role, Row, Spacer, Table, Tabs, Text,
        TextInput, Tree, TreeError, View,
    };
}
