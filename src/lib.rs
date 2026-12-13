//! Taracea — a cross-platform UI framework for systems tools.
//!
//! One Rust core, three media: terminal cells, native windows and browser
//! documents. Write the interface once; render it everywhere with the same
//! semantics and the same geometry.
//!
//! This is `0.0.1`, the name-holding release. It publishes the ABI identifier
//! and the version. The semantic tree, the shared layout engine, the wire
//! format and the hosts land in `0.1.0`.
//!
//! ```
//! assert_eq!(taracea::ABI, "taracea:ui@1");
//! assert_eq!(taracea::about(), "Taracea — one interface, three media.");
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

/// The ABI package this framework implements.
pub const ABI: &str = "taracea:ui@1";

/// Version of this crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// One-line description of the project.
#[must_use]
pub const fn about() -> &'static str {
    "Taracea — one interface, three media."
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_the_contract() {
        assert_eq!(ABI, "taracea:ui@1");
        assert_eq!(VERSION, "0.0.1");
        assert!(about().contains("three media"));
    }
}
