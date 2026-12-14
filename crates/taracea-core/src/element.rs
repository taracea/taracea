//! The fluent element builder.

use crate::ids::NodeId;
use crate::props::{AxisAlignment, Basis, ContentAlignment, Overflow, Props, Thickness};
use crate::tree::{Kind, Node, NodeState, Role, Tree, default_role};

/// A node under construction.
///
/// `Element` is the only builder. Chaining methods mutates the node; [`build`]
/// flattens the element tree into a pre-order [`Tree`]. Validation is a separate
/// step so the host and the conformance kit can apply their own limits.
///
/// [`build`]: Element::build
#[derive(Clone, PartialEq, Debug)]
pub struct Element {
    kind: Kind,
    key: Option<u64>,
    role: Role,
    state: NodeState,
    props: Props,
    children: Vec<Element>,
}

impl Element {
    /// Creates an element of the given kind with the kind's defaults.
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        let mut props = Props::default();
        match kind {
            Kind::Button | Kind::TextBox => {
                props.focusable = true;
                props.shrink = 0.0;
            }
            Kind::Text | Kind::Heading => props.shrink = 0.0,
            Kind::Spacer => {
                props.grow = 1.0;
                props.shrink = 1.0;
                props.basis = Basis::Units(0.0);
            }
            Kind::Table => props.overflow = Overflow::Scroll,
            _ => {}
        }
        Self {
            kind,
            key: None,
            role: Role::None,
            state: NodeState::default(),
            props,
            children: Vec::new(),
        }
    }

    /// Sets the stable identity.
    #[must_use]
    pub fn key(mut self, key: u64) -> Self {
        self.key = Some(key);
        self
    }

    /// Sets an explicit accessibility role.
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Replaces the accessibility state.
    #[must_use]
    pub const fn state(mut self, state: NodeState) -> Self {
        self.state = state;
        self
    }

    /// Sets the checked state.
    #[must_use]
    pub const fn checked(mut self, value: bool) -> Self {
        self.state.checked = Some(value);
        self
    }

    /// Sets the expanded state.
    #[must_use]
    pub const fn expanded(mut self, value: bool) -> Self {
        self.state.expanded = Some(value);
        self
    }

    /// Sets the selected state.
    #[must_use]
    pub const fn selected(mut self, value: bool) -> Self {
        self.state.selected = Some(value);
        self
    }

    /// Sets visible text.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.props.text = Some(text.into());
        self
    }

    /// Sets a textbox value.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.props.value = Some(value.into());
        self
    }

    /// Sets the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.props.label = Some(label.into());
        self
    }

    /// Sets the app-defined intent.
    #[must_use]
    pub const fn action(mut self, action: u32) -> Self {
        self.props.action = Some(action);
        self
    }

    /// Sets the flex grow factor.
    #[must_use]
    pub const fn grow(mut self, grow: f32) -> Self {
        self.props.grow = grow;
        self
    }

    /// Sets the flex shrink factor.
    #[must_use]
    pub const fn shrink(mut self, shrink: f32) -> Self {
        self.props.shrink = shrink;
        self
    }

    /// Sets the initial main-axis size.
    #[must_use]
    pub const fn basis(mut self, basis: Basis) -> Self {
        self.props.basis = basis;
        self
    }

    /// Sets padding.
    #[must_use]
    pub const fn padding(mut self, padding: Thickness) -> Self {
        self.props.padding = padding;
        self
    }

    /// Sets the gap between children.
    #[must_use]
    pub const fn gap(mut self, gap: f32) -> Self {
        self.props.gap = gap;
        self
    }

    /// Sets cross-axis alignment.
    #[must_use]
    pub const fn align(mut self, align: AxisAlignment) -> Self {
        self.props.align = align;
        self
    }

    /// Sets main-axis distribution.
    #[must_use]
    pub const fn justify(mut self, justify: ContentAlignment) -> Self {
        self.props.justify = justify;
        self
    }

    /// Enables or disables wrapping.
    #[must_use]
    pub const fn wrap(mut self, wrap: bool) -> Self {
        self.props.wrap = wrap;
        self
    }

    /// Sets overflow handling.
    #[must_use]
    pub const fn overflow(mut self, overflow: Overflow) -> Self {
        self.props.overflow = overflow;
        self
    }

    /// Sets the minimum width.
    #[must_use]
    pub const fn min_width(mut self, value: f32) -> Self {
        self.props.min_width = Some(value);
        self
    }

    /// Sets the minimum height.
    #[must_use]
    pub const fn min_height(mut self, value: f32) -> Self {
        self.props.min_height = Some(value);
        self
    }

    /// Sets the maximum width.
    #[must_use]
    pub const fn max_width(mut self, value: f32) -> Self {
        self.props.max_width = Some(value);
        self
    }

    /// Sets the maximum height.
    #[must_use]
    pub const fn max_height(mut self, value: f32) -> Self {
        self.props.max_height = Some(value);
        self
    }

    /// Sets the disabled flag.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.props.disabled = disabled;
        self
    }

    /// Sets the focusable flag.
    #[must_use]
    pub const fn focusable(mut self, focusable: bool) -> Self {
        self.props.focusable = focusable;
        self
    }

    /// Sets the autofocus flag.
    #[must_use]
    pub const fn autofocus(mut self, autofocus: bool) -> Self {
        self.props.autofocus = autofocus;
        self
    }

    /// Appends one child.
    #[must_use]
    pub fn child(mut self, child: Element) -> Self {
        self.children.push(child);
        self
    }

    /// Appends several children.
    #[must_use]
    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = Element>,
    {
        self.children.extend(children);
        self
    }

    /// Flattens the element into a pre-order tree.
    ///
    /// The result is not validated; call [`Tree::validate`].
    #[must_use]
    pub fn build(self) -> Tree {
        let mut nodes = Vec::new();
        let root = self.push_into(&mut nodes);
        Tree { root, nodes }
    }

    /// Rebuilds an element tree from a flattened tree.
    ///
    /// A valid tree is pre-order, so building the result reproduces the same
    /// ids, order and properties. This is the inverse of [`Element::build`]
    /// for hosts that receive complete snapshots instead of elements.
    #[must_use]
    pub fn from_tree(tree: &Tree) -> Self {
        Self::node_from(tree, tree.root)
    }

    fn node_from(tree: &Tree, id: NodeId) -> Self {
        let Some(node) = tree.node(id) else {
            return Self::new(Kind::Text);
        };
        Self {
            kind: node.kind,
            key: node.key,
            role: node.role,
            state: node.state,
            props: node.props.clone(),
            children: node
                .children
                .iter()
                .map(|child| Self::node_from(tree, *child))
                .collect(),
        }
    }

    fn push_into(self, nodes: &mut Vec<Node>) -> NodeId {
        let id = NodeId(nodes.len() as u32);
        let Element {
            kind,
            key,
            role,
            state,
            props,
            children,
        } = self;
        let role = if role == Role::None {
            default_role(kind)
        } else {
            role
        };
        nodes.push(Node {
            id,
            key,
            kind,
            role,
            state,
            props,
            children: Vec::new(),
        });
        let child_ids = children
            .into_iter()
            .map(|child| child.push_into(nodes))
            .collect();
        nodes[id.index()].children = child_ids;
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::Thickness;

    #[test]
    fn builds_in_pre_order() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Heading).text("Files"))
            .child(
                Element::new(Kind::Row)
                    .child(Element::new(Kind::Button).text("Refresh"))
                    .child(Element::new(Kind::Text).text("idle")),
            )
            .build();
        assert_eq!(tree.len(), 5);
        assert_eq!(tree.root, NodeId(0));
        assert_eq!(tree.nodes[0].children, vec![NodeId(1), NodeId(2)]);
        assert_eq!(tree.nodes[2].children, vec![NodeId(3), NodeId(4)]);
    }

    #[test]
    fn a_round_trip_through_a_tree_preserves_the_element() {
        let tree = Element::new(Kind::Column)
            .key(7)
            .padding(Thickness::uniform(4.0))
            .child(Element::new(Kind::Heading).text("Files"))
            .child(
                Element::new(Kind::Row)
                    .gap(2.0)
                    .child(Element::new(Kind::Button).text("Refresh").action(1))
                    .child(Element::new(Kind::Text).role(Role::Status).text("idle")),
            )
            .build();
        let rebuilt = Element::from_tree(&tree).build();
        assert_eq!(rebuilt, tree);
    }

    #[test]
    fn applies_kind_defaults() {
        let button = Element::new(Kind::Button).build();
        assert!(button.nodes[0].props.focusable);
        assert_eq!(button.nodes[0].props.shrink, 0.0);
        assert_eq!(button.nodes[0].role, Role::Button);

        let table = Element::new(Kind::Table).build();
        assert_eq!(table.nodes[0].props.overflow, Overflow::Scroll);
        assert_eq!(table.nodes[0].role, Role::Table);

        let spacer = Element::new(Kind::Spacer).build();
        assert_eq!(spacer.nodes[0].props.grow, 1.0);
        assert_eq!(spacer.nodes[0].props.shrink, 1.0);
        assert_eq!(spacer.nodes[0].props.basis, Basis::Units(0.0));
    }

    #[test]
    fn explicit_role_wins() {
        let tree = Element::new(Kind::Button).role(Role::Tab).build();
        assert_eq!(tree.nodes[0].role, Role::Tab);
    }

    #[test]
    fn chained_props_reach_the_tree() {
        let tree = Element::new(Kind::Container)
            .padding(Thickness::uniform(4.0))
            .gap(2.0)
            .align(AxisAlignment::Center)
            .wrap(true)
            .build();
        let props = &tree.nodes[0].props;
        assert_eq!(props.padding, Thickness::uniform(4.0));
        assert_eq!(props.gap, 2.0);
        assert_eq!(props.align, AxisAlignment::Center);
        assert!(props.wrap);
    }
}
