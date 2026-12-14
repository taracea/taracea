//! Node identity.

use std::fmt;

/// Identifier of a node inside one [`crate::Tree`].
///
/// `NodeId`s are frame-local indices assigned in pre-order by
/// [`crate::Element::build`]. They are used for geometry, host commands and
/// diagnostics; stable identity is [`crate::Node::key`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct NodeId(pub u32);

impl NodeId {
    /// Creates a node id from its index.
    #[must_use]
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    /// Returns the index into [`crate::Tree::nodes`].
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_its_index() {
        assert_eq!(NodeId::new(7).index(), 7);
        assert_eq!(NodeId(7).to_string(), "#7");
    }
}
