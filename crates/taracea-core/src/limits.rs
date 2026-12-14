//! Portable limits applied by every host.

/// Bounds a host applies before mounting a tree or executing effects.
///
/// A host may lower a limit; it must not raise the portable maximum without a
/// new ABI version.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Maximum number of nodes in one tree.
    pub max_nodes: usize,
    /// Maximum depth from the root.
    pub max_depth: usize,
    /// Maximum number of children per node.
    pub max_children: usize,
    /// Maximum length of one string, in bytes.
    pub max_string: usize,
    /// Maximum number of effects in one update.
    pub max_effects: usize,
}

impl Limits {
    /// The V1 portable limits.
    pub const V1: Self = Self {
        max_nodes: 4096,
        max_depth: 64,
        max_children: 4096,
        max_string: 64 * 1024,
        max_effects: 256,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::V1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_portable_limits() {
        let limits = Limits::default();
        assert_eq!(limits.max_nodes, 4096);
        assert_eq!(limits.max_depth, 64);
        assert_eq!(limits.max_children, 4096);
        assert_eq!(limits.max_string, 64 * 1024);
        assert_eq!(limits.max_effects, 256);
    }
}
