//! The semantic view tree.
//!
//! An app never draws. It builds an [`Element`], which is flattened into a flat
//! [`Tree`] of [`Node`]s addressed by [`NodeId`]. Hosts interpret that tree into
//! their own widgets; the app never sees a terminal, a DOM or a window.

use std::fmt;

/// Stable identifier of a node inside a [`Tree`].
///
/// Identifiers are indices into [`Tree::nodes`], assigned in pre-order when the
/// element is built.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct NodeId(pub u32);

impl NodeId {
    /// The node's position in [`Tree::nodes`].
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

/// The primitive a node represents.
///
/// This set is the portable core. A host that cannot implement one must reject
/// the tree explicitly instead of degrading silently.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A neutral container.
    View,
    /// Horizontal flex container.
    Row,
    /// Vertical flex container.
    Column,
    /// Flexible empty space.
    Spacer,
    /// A run of text.
    Text,
    /// A pressable action.
    Button,
    /// An editable single-line field.
    TextInput,
    /// A tabular data view.
    Table,
    /// A tab strip.
    Tabs,
    /// A section heading.
    Heading,
}

impl Kind {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Row => "row",
            Self::Column => "column",
            Self::Spacer => "spacer",
            Self::Text => "text",
            Self::Button => "button",
            Self::TextInput => "text-input",
            Self::Table => "table",
            Self::Tabs => "tabs",
            Self::Heading => "heading",
        }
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
    /// Button.
    Button,
    /// Editable text.
    TextBox,
    /// Table or grid.
    Table,
    /// Tab list.
    TabList,
    /// Transient status message.
    Status,
}

impl Role {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Heading => "heading",
            Self::Button => "button",
            Self::TextBox => "textbox",
            Self::Table => "table",
            Self::TabList => "tablist",
            Self::Status => "status",
        }
    }
}

/// Semantic properties of a node.
///
/// Props are portable and semantic: no colors, no pixels, no platform handles.
/// Geometry is expressed as intent (`grow`, `padding`, `gap`, minimums) and
/// resolved by the shared layout engine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    /// Text content, for text-bearing primitives.
    pub text: Option<String>,
    /// Accessibility label, when the text is not enough.
    pub label: Option<String>,
    /// Flex grow factor. `0.0` means "do not grow".
    pub grow: f32,
    /// Inner spacing, in logical units.
    pub padding: f32,
    /// Spacing between children, in logical units.
    pub gap: f32,
    /// Minimum width hint, in logical units.
    pub min_width: f32,
    /// Minimum height hint, in logical units.
    pub min_height: f32,
    /// The node cannot be activated.
    pub disabled: bool,
    /// The node participates in keyboard focus.
    pub focusable: bool,
    /// The node requests focus when its screen appears.
    pub autofocus: bool,
}

/// A node of the semantic tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Identifier, equal to the node's index in [`Tree::nodes`].
    pub id: NodeId,
    /// Primitive kind.
    pub kind: Kind,
    /// Accessibility role.
    pub role: Role,
    /// Semantic properties.
    pub props: Props,
    /// Children, in visual order.
    pub children: Vec<NodeId>,
}

/// A flat, validated semantic tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Root node.
    pub root: NodeId,
    /// Nodes, indexed by [`NodeId`].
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

    /// Checks the structural invariants a host may rely on.
    ///
    /// # Errors
    ///
    /// Returns the first violation: an empty tree, an out-of-range root, an id
    /// that does not match its index, a child out of range, a cycle, or a node
    /// unreachable from the root.
    pub fn validate(&self) -> Result<(), TreeError> {
        if self.nodes.is_empty() {
            return Err(TreeError::Empty);
        }
        if self.root.index() >= self.nodes.len() {
            return Err(TreeError::RootOutOfRange(self.root.0));
        }
        for (index, node) in self.nodes.iter().enumerate() {
            if node.id.index() != index {
                return Err(TreeError::IdMismatch {
                    index,
                    id: node.id.0,
                });
            }
            for child in &node.children {
                if child.index() >= self.nodes.len() {
                    return Err(TreeError::ChildOutOfRange {
                        parent: node.id.0,
                        child: child.0,
                    });
                }
            }
        }

        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            if seen[id.index()] {
                return Err(TreeError::Cycle(id.0));
            }
            seen[id.index()] = true;
            stack.extend(self.nodes[id.index()].children.iter().copied());
        }
        if seen.iter().any(|visited| !visited) {
            return Err(TreeError::Unreachable);
        }
        Ok(())
    }
}

/// A structural violation in a [`Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeError {
    /// The tree has no nodes.
    Empty,
    /// The root id does not point at a node.
    RootOutOfRange(u32),
    /// A node's id does not match its position.
    IdMismatch {
        /// Position in [`Tree::nodes`].
        index: usize,
        /// The id stored on the node.
        id: u32,
    },
    /// A child id does not point at a node.
    ChildOutOfRange {
        /// Parent id.
        parent: u32,
        /// Offending child id.
        child: u32,
    },
    /// A node is reachable more than once.
    Cycle(u32),
    /// A node is not reachable from the root.
    Unreachable,
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("tree has no nodes"),
            Self::RootOutOfRange(id) => write!(f, "root {id} is out of range"),
            Self::IdMismatch { index, id } => {
                write!(f, "node {index} carries id {id}")
            }
            Self::ChildOutOfRange { parent, child } => {
                write!(f, "node {parent} has out-of-range child {child}")
            }
            Self::Cycle(id) => write!(f, "node {id} is reachable more than once"),
            Self::Unreachable => f.write_str("tree has nodes unreachable from the root"),
        }
    }
}

impl std::error::Error for TreeError {}

/// A declarative element, before it is flattened into a [`Tree`].
///
/// Elements compose through [`Element::child`]. The same element can be rebuilt
/// for every frame; building is cheap and deterministic.
#[derive(Clone, Debug)]
pub struct Element {
    kind: Kind,
    role: Role,
    props: Props,
    children: Vec<Element>,
}

impl Default for Element {
    fn default() -> Self {
        Self::new(Kind::View)
    }
}

impl Element {
    /// Creates an element of the given kind with no props and no children.
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            role: Role::None,
            props: Props::default(),
            children: Vec::new(),
        }
    }

    /// Sets the accessibility role.
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Sets the text content.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.props.text = Some(text.into());
        self
    }

    /// Sets the accessibility label.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Sets the flex grow factor.
    #[must_use]
    pub fn grow(mut self, factor: f32) -> Self {
        self.props.grow = factor;
        self
    }

    /// Sets inner spacing.
    #[must_use]
    pub fn padding(mut self, units: f32) -> Self {
        self.props.padding = units;
        self
    }

    /// Sets spacing between children.
    #[must_use]
    pub fn gap(mut self, units: f32) -> Self {
        self.props.gap = units;
        self
    }

    /// Sets the minimum width hint.
    #[must_use]
    pub fn min_width(mut self, units: f32) -> Self {
        self.props.min_width = units;
        self
    }

    /// Sets the minimum height hint.
    #[must_use]
    pub fn min_height(mut self, units: f32) -> Self {
        self.props.min_height = units;
        self
    }

    /// Marks the element as disabled.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    /// Makes the element focusable.
    #[must_use]
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.props.focusable = focusable;
        self
    }

    /// Requests focus when the screen appears.
    #[must_use]
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.props.autofocus = autofocus;
        self
    }

    /// Appends a child.
    #[must_use]
    pub fn child(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Appends several children.
    #[must_use]
    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = Self>,
    {
        self.children.extend(children);
        self
    }

    /// Flattens the element into a validated [`Tree`].
    ///
    /// The root is always `#0`; children are assigned in pre-order.
    #[must_use]
    pub fn build(self) -> Tree {
        let mut nodes = Vec::new();
        let root = self.flatten(&mut nodes);
        Tree { root, nodes }
    }

    fn flatten(self, out: &mut Vec<Node>) -> NodeId {
        let id = NodeId(u32::try_from(out.len()).expect("tree exceeds u32 nodes"));
        out.push(Node {
            id,
            kind: self.kind,
            role: self.role,
            props: self.props,
            children: Vec::new(),
        });

        let mut children = Vec::with_capacity(self.children.len());
        for child in self.children {
            children.push(child.flatten(out));
        }
        out[id.index()].children = children;
        id
    }
}

macro_rules! builder {
    ($name:ident, $kind:ident) => {
        /// Builder for the corresponding primitive.
        pub struct $name;

        impl $name {
            /// Creates the element.
            #[must_use]
            #[allow(clippy::new_ret_no_self)]
            pub fn new() -> Element {
                Element::new(Kind::$kind)
            }
        }
    };
}

builder!(View, View);
builder!(Row, Row);
builder!(Column, Column);
builder!(Spacer, Spacer);
builder!(Table, Table);
builder!(Tabs, Tabs);

impl Spacer {
    /// Creates a spacer. It grows by default.
    #[must_use]
    #[allow(clippy::new_ret_no_self)]
    pub fn new_flex() -> Element {
        Element::new(Kind::Spacer).grow(1.0)
    }
}

/// Text builders.
pub struct Text;

impl Text {
    /// Creates a text element.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Element {
        Element::new(Kind::Text).text(text)
    }

    /// Creates a heading.
    #[must_use]
    pub fn heading(text: impl Into<String>) -> Element {
        Element::new(Kind::Heading).text(text).role(Role::Heading)
    }
}

/// Button builder.
pub struct Button;

impl Button {
    /// Creates a focusable button.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Element {
        Element::new(Kind::Button)
            .text(label)
            .role(Role::Button)
            .focusable(true)
    }
}

/// Text input builder.
pub struct TextInput;

impl TextInput {
    /// Creates a focusable text field with a placeholder.
    #[must_use]
    pub fn new(placeholder: impl Into<String>) -> Element {
        Element::new(Kind::TextInput)
            .label(placeholder)
            .role(Role::TextBox)
            .focusable(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Tree {
        Column::new()
            .padding(4.0)
            .gap(2.0)
            .child(Text::heading("Files"))
            .child(Text::new("three entries"))
            .build()
    }

    #[test]
    fn builds_preorder_ids() {
        let tree = sample();
        assert_eq!(tree.root, NodeId(0));
        assert_eq!(tree.len(), 3);
        assert_eq!(tree.nodes[0].kind, Kind::Column);
        assert_eq!(tree.nodes[1].kind, Kind::Heading);
        assert_eq!(tree.nodes[2].kind, Kind::Text);
        assert_eq!(tree.nodes[0].children, vec![NodeId(1), NodeId(2)]);
        assert_eq!(tree.nodes[1].id, NodeId(1));
    }

    #[test]
    fn keeps_props_and_roles() {
        let tree = Button::new("Refresh").build();
        let node = tree.node(NodeId(0)).unwrap();
        assert_eq!(node.role, Role::Button);
        assert_eq!(node.props.text.as_deref(), Some("Refresh"));
        assert!(node.props.focusable);
    }

    #[test]
    fn validates_a_built_tree() {
        assert_eq!(sample().validate(), Ok(()));
    }

    #[test]
    fn detects_an_out_of_range_child() {
        let mut tree = sample();
        tree.nodes[0].children.push(NodeId(99));
        assert!(matches!(
            tree.validate(),
            Err(TreeError::ChildOutOfRange { .. })
        ));
    }

    #[test]
    fn detects_a_cycle() {
        let mut tree = sample();
        tree.nodes[2].children.push(NodeId(0));
        assert_eq!(tree.validate(), Err(TreeError::Cycle(0)));
    }

    #[test]
    fn detects_an_unreachable_node() {
        let tree = Tree {
            root: NodeId(0),
            nodes: vec![
                Node {
                    id: NodeId(0),
                    kind: Kind::View,
                    role: Role::None,
                    props: Props::default(),
                    children: vec![],
                },
                Node {
                    id: NodeId(1),
                    kind: Kind::View,
                    role: Role::None,
                    props: Props::default(),
                    children: vec![],
                },
            ],
        };
        assert_eq!(tree.validate(), Err(TreeError::Unreachable));
    }

    #[test]
    fn detects_an_empty_tree() {
        let tree = Tree {
            root: NodeId(0),
            nodes: vec![],
        };
        assert_eq!(tree.validate(), Err(TreeError::Empty));
    }
}
