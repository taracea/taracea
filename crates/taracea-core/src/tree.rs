//! The semantic tree.

use std::fmt;

use crate::ids::NodeId;
use crate::limits::Limits;
use crate::props::Props;
use crate::validate::{ValidationError, validate_tree};

/// The primitive a node represents.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A neutral flex container.
    Container,
    /// A horizontal flex container.
    Row,
    /// A vertical flex container.
    Column,
    /// Flexible empty space.
    Spacer,
    /// A run of text.
    Text,
    /// A section heading.
    Heading,
    /// An activatable action.
    Button,
    /// A single-line editable field.
    TextBox,
    /// A table, represented as a column of rows.
    Table,
    /// A tab strip.
    TabList,
}

impl Kind {
    /// Lowercase, stable name used by hosts and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::Row => "row",
            Self::Column => "column",
            Self::Spacer => "spacer",
            Self::Text => "text",
            Self::Heading => "heading",
            Self::Button => "button",
            Self::TextBox => "textbox",
            Self::Table => "table",
            Self::TabList => "tablist",
        }
    }

    /// Whether the kind is a leaf that cannot have children.
    #[must_use]
    pub const fn is_leaf(self) -> bool {
        matches!(
            self,
            Self::Spacer | Self::Text | Self::Heading | Self::Button | Self::TextBox
        )
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Accessibility role of a node.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Role {
    /// No explicit role.
    #[default]
    None,
    /// Section heading.
    Heading,
    /// Activatable action.
    Button,
    /// Editable text.
    TextBox,
    /// Tabular data.
    Table,
    /// Table row.
    Row,
    /// Column header cell.
    ColumnHeader,
    /// Row header cell.
    RowHeader,
    /// Data cell.
    Cell,
    /// Tab strip.
    TabList,
    /// One tab.
    Tab,
    /// Transient status.
    Status,
}

impl Role {
    /// Lowercase, stable name used by hosts and goldens.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Heading => "heading",
            Self::Button => "button",
            Self::TextBox => "textbox",
            Self::Table => "table",
            Self::Row => "row",
            Self::ColumnHeader => "columnheader",
            Self::RowHeader => "rowheader",
            Self::Cell => "cell",
            Self::TabList => "tablist",
            Self::Tab => "tab",
            Self::Status => "status",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The default role of a kind when the app leaves `role = None`.
#[must_use]
pub const fn default_role(kind: Kind) -> Role {
    match kind {
        Kind::Heading => Role::Heading,
        Kind::Button => Role::Button,
        Kind::TextBox => Role::TextBox,
        Kind::Table => Role::Table,
        Kind::TabList => Role::TabList,
        Kind::Container | Kind::Row | Kind::Column | Kind::Spacer | Kind::Text => Role::None,
    }
}

/// Accessibility state of a node.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct NodeState {
    /// Tri-state checked state.
    pub checked: Option<bool>,
    /// Disclosure state.
    pub expanded: Option<bool>,
    /// Selection state.
    pub selected: Option<bool>,
}

impl NodeState {
    /// State with only `checked` set.
    #[must_use]
    pub const fn checked(value: bool) -> Self {
        Self {
            checked: Some(value),
            expanded: None,
            selected: None,
        }
    }

    /// State with only `expanded` set.
    #[must_use]
    pub const fn expanded(value: bool) -> Self {
        Self {
            checked: None,
            expanded: Some(value),
            selected: None,
        }
    }

    /// State with only `selected` set.
    #[must_use]
    pub const fn selected(value: bool) -> Self {
        Self {
            checked: None,
            expanded: None,
            selected: Some(value),
        }
    }
}

/// One node of the flat semantic tree.
#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    /// Index in [`Tree::nodes`].
    pub id: NodeId,
    /// Stable app-chosen identity, when present.
    pub key: Option<u64>,
    /// Primitive kind.
    pub kind: Kind,
    /// Accessibility role.
    pub role: Role,
    /// Accessibility state.
    pub state: NodeState,
    /// Semantic properties.
    pub props: Props,
    /// Children, in visual order.
    pub children: Vec<NodeId>,
}

/// A flat, pre-order semantic tree.
#[derive(Clone, PartialEq, Debug)]
pub struct Tree {
    /// Root node.
    pub root: NodeId,
    /// Nodes indexed by [`NodeId`].
    pub nodes: Vec<Node>,
}

impl Tree {
    /// Returns the node with the given id.
    #[must_use]
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.index())
    }

    /// Number of nodes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree has no nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Validates the tree against the V1 limits.
    ///
    /// # Errors
    ///
    /// Returns the first structural, limit, key, kind or prop violation.
    pub fn validate(&self) -> Result<(), ValidationError> {
        self.validate_with(&Limits::default())
    }

    /// Validates the tree against custom limits.
    ///
    /// # Errors
    ///
    /// Returns the first structural, limit, key, kind or prop violation.
    pub fn validate_with(&self, limits: &Limits) -> Result<(), ValidationError> {
        validate_tree(self, limits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_names_are_stable() {
        assert_eq!(Kind::Container.as_str(), "container");
        assert_eq!(Kind::TextBox.as_str(), "textbox");
        assert_eq!(Kind::TabList.as_str(), "tablist");
    }

    #[test]
    fn default_roles_follow_the_contract() {
        assert_eq!(default_role(Kind::Heading), Role::Heading);
        assert_eq!(default_role(Kind::Button), Role::Button);
        assert_eq!(default_role(Kind::TextBox), Role::TextBox);
        assert_eq!(default_role(Kind::Table), Role::Table);
        assert_eq!(default_role(Kind::TabList), Role::TabList);
        assert_eq!(default_role(Kind::Container), Role::None);
    }

    #[test]
    fn leaf_kinds_are_marked() {
        assert!(Kind::Text.is_leaf());
        assert!(Kind::Button.is_leaf());
        assert!(!Kind::Container.is_leaf());
        assert!(!Kind::Table.is_leaf());
    }
}
