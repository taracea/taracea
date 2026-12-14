//! Taracea — a cross-platform UI framework for systems tools.
//!
//! One Rust core, three media: terminal cells, native windows and browser
//! documents. The app builds a semantic tree; the host interprets it with one
//! shared geometry.
//!
//! This is the `0.1.0` release: the first framework release, targeting
//! `taracea:app/guest@1`. The published `0.0.1` remains a name-holding release
//! with the historical `taracea:ui@1` string.
//!
//! ```
//! use taracea::prelude::*;
//!
//! let tree = Element::new(Kind::Column)
//!     .child(Element::new(Kind::Heading).text("Files"))
//!     .build();
//! assert_eq!(tree.validate(), Ok(()));
//! assert_eq!(taracea::ABI, "taracea:app/guest@1");
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub use taracea_core::*;

/// The ABI family implemented by this crate.
///
/// The concrete WIT package is `taracea:app@1.0.0` and the concrete component
/// type is `taracea:app/guest@1.0.0`; `@1` is the major-family shorthand.
pub const ABI: &str = "taracea:app/guest@1";

/// The concrete WIT package version.
pub const ABI_PACKAGE: &str = "taracea:app@1.0.0";

/// The crate version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One-line description of the project.
#[must_use]
pub const fn about() -> &'static str {
    "Taracea — one interface, three media."
}

/// The core prelude, re-exported at the facade.
pub mod prelude {
    pub use taracea_core::prelude::*;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_the_contract() {
        assert_eq!(ABI, "taracea:app/guest@1");
        assert_eq!(ABI_PACKAGE, "taracea:app@1.0.0");
        assert_eq!(VERSION, "0.1.0");
        assert!(about().contains("three media"));
    }

    #[test]
    fn facade_reexports_the_core() {
        let tree = Element::new(Kind::Text).text("hola").build();
        assert_eq!(tree.validate(), Ok(()));
    }
}
