//! Taracea — a cross-platform UI framework for systems tools.
//!
//! One Rust core, three media: terminal cells, native windows and browser
//! documents. The app builds a semantic tree; a host interprets it with the
//! shared layout engine. The same geometry is rendered at three resolutions.
//!
//! ```
//! use taracea::prelude::*;
//!
//! let tree = Column::new()
//!     .padding(4.0)
//!     .child(Text::heading("Files"))
//!     .child(Button::new("Refresh"))
//!     .build();
//!
//! let layout = LayoutEngine::new()
//!     .compute(&tree, 320.0, 200.0, &MonospaceMetrics::default())
//!     .unwrap();
//!
//! assert_eq!(layout.rect(NodeId(1)).unwrap().x, 4.0);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub use taracea_abi::{ABI, Limits, WIRE_VERSION, WireError, decode_tree, encode_tree};
pub use taracea_core::prelude::*;
pub use taracea_layout::{Layout, LayoutEngine, Metrics, MonospaceMetrics, Rect, TextSize};

/// Version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Everything an app needs in scope: core primitives, layout and the wire.
pub mod prelude {
    pub use crate::{
        ABI, Layout, LayoutEngine, Limits, Metrics, MonospaceMetrics, Rect, TextSize, VERSION,
        WIRE_VERSION, WireError, decode_tree, encode_tree,
    };
    pub use taracea_core::prelude::*;
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;

    #[test]
    fn facade_exposes_a_working_stack() {
        let tree = Column::new().child(Text::new("hola")).build();
        let layout = LayoutEngine::new()
            .compute(&tree, 100.0, 50.0, &MonospaceMetrics::default())
            .unwrap();
        assert!(layout.rect(NodeId(1)).is_some());

        let decoded = decode_tree(&encode_tree(&tree), &Limits::default()).unwrap();
        assert_eq!(decoded, tree);
    }

    #[test]
    fn version_matches_the_manifest() {
        assert_eq!(VERSION, "0.0.1");
    }
}
