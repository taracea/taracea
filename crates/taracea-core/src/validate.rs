//! Tree and effect validation.

use std::collections::HashSet;
use std::fmt;

use crate::effect::Effect;
use crate::limits::Limits;
use crate::props::{AxisAlignment, Basis, ContentAlignment, Overflow, Props};
use crate::tree::{Kind, Node, Role, Tree};

/// The first contract violation found in a tree or effect list.
///
/// Variant fields are self-describing and intentionally undocumented.
#[allow(missing_docs)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ValidationError {
    /// The tree has no nodes.
    Empty,
    /// The root id is outside the node table.
    RootOutOfRange { root: u32 },
    /// The root is not the first node in pre-order.
    RootNotFirst { root: u32 },
    /// A node id does not match its index.
    IdMismatch { index: usize, id: u32 },
    /// A child id is outside the node table.
    ChildOutOfRange { parent: u32, child: u32 },
    /// A parent lists the same child twice.
    DuplicateChild { parent: u32, child: u32 },
    /// A child does not come after its parent in pre-order.
    PreOrderViolation { parent: u32, child: u32 },
    /// A node is reachable from more than one parent.
    SharedNode { node: u32 },
    /// A node is not reachable from the root.
    Orphan { node: u32 },
    /// The tree exceeds the node limit.
    TooManyNodes { count: usize, max: usize },
    /// The tree exceeds the depth limit.
    TooDeep { depth: usize, max: usize },
    /// A node exceeds the children limit.
    TooManyChildren {
        parent: u32,
        count: usize,
        max: usize,
    },
    /// Two nodes share a key.
    DuplicateKey { key: u64 },
    /// A string exceeds the limit.
    StringTooLong {
        node: u32,
        field: &'static str,
        len: usize,
        max: usize,
    },
    /// A leaf kind has children.
    LeafHasChildren { node: u32, kind: Kind },
    /// A table child is not a row.
    TableChildNotRow { node: u32, child_kind: Kind },
    /// A table row child is not a text cell.
    RowChildNotText { node: u32, child_kind: Kind },
    /// A table row has no cells.
    RowWithoutCells { node: u32 },
    /// A tablist child is not a tab button.
    TabListChildNotTab {
        node: u32,
        child_kind: Kind,
        role: Role,
    },
    /// A tablist does not have exactly one selected tab.
    SelectedTabCount { node: u32, count: usize },
    /// A prop is set on a kind that does not use it.
    PropNotApplicable {
        node: u32,
        prop: &'static str,
        kind: Kind,
    },
    /// A numeric prop is negative or not finite.
    InvalidNumber { node: u32, prop: &'static str },
    /// A minimum is greater than its maximum.
    MinGreaterThanMax { node: u32, axis: &'static str },
    /// `autofocus` was set on a node that is not focusable.
    AutofocusNotFocusable { node: u32 },
    /// The effect list exceeds the limit.
    TooManyEffects { count: usize, max: usize },
    /// Two effects share a request id.
    DuplicateRequest { request: u32 },
    /// A call effect has no operation name.
    EmptyOperation { request: u32 },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the tree has no nodes"),
            Self::RootOutOfRange { root } => write!(f, "root #{root} is out of range"),
            Self::RootNotFirst { root } => {
                write!(f, "root #{root} is not the first node in pre-order")
            }
            Self::IdMismatch { index, id } => {
                write!(f, "node at index {index} has id #{id}")
            }
            Self::ChildOutOfRange { parent, child } => {
                write!(f, "node #{parent} has out-of-range child #{child}")
            }
            Self::DuplicateChild { parent, child } => {
                write!(f, "node #{parent} lists child #{child} twice")
            }
            Self::PreOrderViolation { parent, child } => {
                write!(f, "child #{child} does not come after parent #{parent}")
            }
            Self::SharedNode { node } => write!(f, "node #{node} has more than one parent"),
            Self::Orphan { node } => write!(f, "node #{node} is not reachable from the root"),
            Self::TooManyNodes { count, max } => {
                write!(f, "tree has {count} nodes, limit is {max}")
            }
            Self::TooDeep { depth, max } => {
                write!(f, "tree depth {depth} exceeds {max}")
            }
            Self::TooManyChildren { parent, count, max } => {
                write!(f, "node #{parent} has {count} children, limit is {max}")
            }
            Self::DuplicateKey { key } => write!(f, "key {key} appears more than once"),
            Self::StringTooLong {
                node,
                field,
                len,
                max,
            } => write!(
                f,
                "node #{node} field {field} is {len} bytes, limit is {max}"
            ),
            Self::LeafHasChildren { node, kind } => {
                write!(f, "leaf node #{node} ({kind}) has children")
            }
            Self::TableChildNotRow { node, child_kind } => {
                write!(f, "table #{node} has a {child_kind} child; expected row")
            }
            Self::RowChildNotText { node, child_kind } => {
                write!(
                    f,
                    "table row #{node} has a {child_kind} child; expected text"
                )
            }
            Self::RowWithoutCells { node } => {
                write!(f, "table row #{node} has no cells")
            }
            Self::TabListChildNotTab {
                node,
                child_kind,
                role,
            } => write!(
                f,
                "tablist #{node} has a {child_kind} child with role {role}; expected button/tab"
            ),
            Self::SelectedTabCount { node, count } => {
                write!(f, "tablist #{node} has {count} selected tabs; expected one")
            }
            Self::PropNotApplicable { node, prop, kind } => {
                write!(f, "node #{node} ({kind}) does not use prop {prop}")
            }
            Self::InvalidNumber { node, prop } => {
                write!(f, "node #{node} prop {prop} is negative or not finite")
            }
            Self::MinGreaterThanMax { node, axis } => {
                write!(f, "node #{node} min_{axis} is greater than max_{axis}")
            }
            Self::AutofocusNotFocusable { node } => {
                write!(f, "node #{node} has autofocus but is not focusable")
            }
            Self::TooManyEffects { count, max } => {
                write!(f, "update has {count} effects, limit is {max}")
            }
            Self::DuplicateRequest { request } => {
                write!(f, "request {request} appears more than once")
            }
            Self::EmptyOperation { request } => {
                write!(f, "call request {request} has an empty operation")
            }
        }
    }
}

impl std::error::Error for ValidationError {}

fn is_non_negative(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}

fn is_container(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Container | Kind::Row | Kind::Column | Kind::Table | Kind::TabList
    )
}

fn is_text_bearing(kind: Kind) -> bool {
    matches!(kind, Kind::Text | Kind::Heading | Kind::Button)
}

fn check_string(
    node: &Node,
    field: &'static str,
    value: &Option<String>,
    limits: &Limits,
) -> Result<(), ValidationError> {
    if let Some(value) = value
        && value.len() > limits.max_string
    {
        return Err(ValidationError::StringTooLong {
            node: node.id.0,
            field,
            len: value.len(),
            max: limits.max_string,
        });
    }
    Ok(())
}

fn check_finite(node: u32, prop: &'static str, value: f32) -> Result<(), ValidationError> {
    if is_non_negative(value) {
        Ok(())
    } else {
        Err(ValidationError::InvalidNumber { node, prop })
    }
}

fn check_prop_applies(
    node: &Node,
    applies: bool,
    prop: &'static str,
) -> Result<(), ValidationError> {
    if applies {
        Ok(())
    } else {
        Err(ValidationError::PropNotApplicable {
            node: node.id.0,
            prop,
            kind: node.kind,
        })
    }
}

fn validate_props(node: &Node, limits: &Limits) -> Result<(), ValidationError> {
    let props: &Props = &node.props;
    let id = node.id.0;

    check_string(node, "text", &props.text, limits)?;
    check_string(node, "value", &props.value, limits)?;
    check_string(node, "label", &props.label, limits)?;

    if props.text.is_some() {
        check_prop_applies(node, is_text_bearing(node.kind), "text")?;
    }
    if props.value.is_some() {
        check_prop_applies(node, node.kind == Kind::TextBox, "value")?;
    }

    check_finite(id, "grow", props.grow)?;
    check_finite(id, "shrink", props.shrink)?;
    if let Basis::Units(value) = props.basis {
        check_finite(id, "basis", value)?;
    }
    check_finite(id, "gap", props.gap)?;
    for (edge, value) in [
        ("padding.top", props.padding.top),
        ("padding.right", props.padding.right),
        ("padding.bottom", props.padding.bottom),
        ("padding.left", props.padding.left),
    ] {
        check_finite(id, edge, value)?;
    }

    if !props.padding.is_zero() {
        check_prop_applies(node, is_container(node.kind), "padding")?;
    }
    if props.gap != 0.0 {
        check_prop_applies(node, is_container(node.kind), "gap")?;
    }
    if props.align != AxisAlignment::Stretch {
        check_prop_applies(node, is_container(node.kind), "align")?;
    }
    if props.justify != ContentAlignment::Start {
        check_prop_applies(
            node,
            matches!(node.kind, Kind::Row | Kind::Column | Kind::Table),
            "justify",
        )?;
    }
    if props.wrap {
        check_prop_applies(
            node,
            matches!(
                node.kind,
                Kind::Text | Kind::Heading | Kind::Row | Kind::Column
            ),
            "wrap",
        )?;
    }
    if props.overflow != Overflow::Visible {
        check_prop_applies(node, is_container(node.kind), "overflow")?;
    }

    for (prop, value) in [
        ("min_width", props.min_width),
        ("min_height", props.min_height),
        ("max_width", props.max_width),
        ("max_height", props.max_height),
    ] {
        if let Some(value) = value {
            check_finite(id, prop, value)?;
        }
    }
    if let (Some(min), Some(max)) = (props.min_width, props.max_width)
        && min > max
    {
        return Err(ValidationError::MinGreaterThanMax {
            node: id,
            axis: "width",
        });
    }
    if let (Some(min), Some(max)) = (props.min_height, props.max_height)
        && min > max
    {
        return Err(ValidationError::MinGreaterThanMax {
            node: id,
            axis: "height",
        });
    }

    if props.autofocus && !props.focusable {
        return Err(ValidationError::AutofocusNotFocusable { node: id });
    }

    Ok(())
}

fn validate_children(tree: &Tree, node: &Node) -> Result<(), ValidationError> {
    if node.kind.is_leaf() && !node.children.is_empty() {
        return Err(ValidationError::LeafHasChildren {
            node: node.id.0,
            kind: node.kind,
        });
    }

    match node.kind {
        Kind::Table => {
            for child in &node.children {
                let row = tree
                    .node(*child)
                    .expect("child ids were checked before kind rules");
                if row.kind != Kind::Row {
                    return Err(ValidationError::TableChildNotRow {
                        node: node.id.0,
                        child_kind: row.kind,
                    });
                }
                if row.children.is_empty() {
                    return Err(ValidationError::RowWithoutCells { node: row.id.0 });
                }
                for cell in &row.children {
                    let cell = tree
                        .node(*cell)
                        .expect("child ids were checked before kind rules");
                    if cell.kind != Kind::Text
                        || !matches!(cell.role, Role::Cell | Role::ColumnHeader | Role::RowHeader)
                    {
                        return Err(ValidationError::RowChildNotText {
                            node: row.id.0,
                            child_kind: cell.kind,
                        });
                    }
                }
            }
        }
        Kind::TabList => {
            let mut selected = 0;
            for child in &node.children {
                let tab = tree
                    .node(*child)
                    .expect("child ids were checked before kind rules");
                if tab.kind != Kind::Button || tab.role != Role::Tab {
                    return Err(ValidationError::TabListChildNotTab {
                        node: node.id.0,
                        child_kind: tab.kind,
                        role: tab.role,
                    });
                }
                if tab.state.selected == Some(true) {
                    selected += 1;
                }
            }
            if selected != 1 {
                return Err(ValidationError::SelectedTabCount {
                    node: node.id.0,
                    count: selected,
                });
            }
        }
        _ => {}
    }

    Ok(())
}

/// Validates a tree against the portable limits and kind rules.
///
/// # Errors
///
/// Returns the first violation.
pub fn validate_tree(tree: &Tree, limits: &Limits) -> Result<(), ValidationError> {
    if tree.nodes.is_empty() {
        return Err(ValidationError::Empty);
    }
    if tree.nodes.len() > limits.max_nodes {
        return Err(ValidationError::TooManyNodes {
            count: tree.nodes.len(),
            max: limits.max_nodes,
        });
    }
    if tree.root.index() >= tree.nodes.len() {
        return Err(ValidationError::RootOutOfRange { root: tree.root.0 });
    }
    if tree.root.0 != 0 {
        return Err(ValidationError::RootNotFirst { root: tree.root.0 });
    }

    let mut keys = HashSet::new();
    for (index, node) in tree.nodes.iter().enumerate() {
        if node.id.index() != index {
            return Err(ValidationError::IdMismatch {
                index,
                id: node.id.0,
            });
        }
        if node.children.len() > limits.max_children {
            return Err(ValidationError::TooManyChildren {
                parent: node.id.0,
                count: node.children.len(),
                max: limits.max_children,
            });
        }

        let mut children = HashSet::new();
        for child in &node.children {
            if child.index() >= tree.nodes.len() {
                return Err(ValidationError::ChildOutOfRange {
                    parent: node.id.0,
                    child: child.0,
                });
            }
            if !children.insert(*child) {
                return Err(ValidationError::DuplicateChild {
                    parent: node.id.0,
                    child: child.0,
                });
            }
            if child.0 <= node.id.0 {
                return Err(ValidationError::PreOrderViolation {
                    parent: node.id.0,
                    child: child.0,
                });
            }
        }

        if let Some(key) = node.key
            && !keys.insert(key)
        {
            return Err(ValidationError::DuplicateKey { key });
        }

        validate_props(node, limits)?;
        validate_children(tree, node)?;
    }

    let mut visited = vec![false; tree.nodes.len()];
    let mut stack = vec![(tree.root, 0usize)];
    while let Some((id, depth)) = stack.pop() {
        if visited[id.index()] {
            return Err(ValidationError::SharedNode { node: id.0 });
        }
        visited[id.index()] = true;
        if depth > limits.max_depth {
            return Err(ValidationError::TooDeep {
                depth,
                max: limits.max_depth,
            });
        }
        for child in &tree.nodes[id.index()].children {
            stack.push((*child, depth + 1));
        }
    }
    for (index, seen) in visited.iter().enumerate() {
        if !seen {
            return Err(ValidationError::Orphan { node: index as u32 });
        }
    }

    Ok(())
}

/// Validates an effect list against the portable limits and request-id rules.
///
/// # Errors
///
/// Returns the first violation.
pub fn validate_effects(effects: &[Effect], limits: &Limits) -> Result<(), ValidationError> {
    if effects.len() > limits.max_effects {
        return Err(ValidationError::TooManyEffects {
            count: effects.len(),
            max: limits.max_effects,
        });
    }

    let mut requests = HashSet::new();
    for effect in effects {
        if let Effect::Call(call) = effect
            && call.op.trim().is_empty()
        {
            return Err(ValidationError::EmptyOperation {
                request: call.request,
            });
        }
        if let Some(request) = effect.request()
            && !requests.insert(request)
        {
            return Err(ValidationError::DuplicateRequest { request });
        }
    }

    Ok(())
}

/// Validates one update: tree plus effects.
///
/// # Errors
///
/// Returns the first tree or effect violation.
pub fn validate_update(
    tree: &Tree,
    effects: &[Effect],
    limits: &Limits,
) -> Result<(), ValidationError> {
    validate_tree(tree, limits)?;
    validate_effects(effects, limits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::Element;
    use crate::tree::NodeState;

    fn node(id: u32, kind: Kind, role: Role, children: Vec<u32>) -> Node {
        Node {
            id: crate::ids::NodeId(id),
            key: None,
            kind,
            role,
            state: NodeState::default(),
            props: Props::default(),
            children: children.into_iter().map(crate::ids::NodeId).collect(),
        }
    }

    #[test]
    fn accepts_a_small_container_tree() {
        let tree = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![
                node(0, Kind::Column, Role::None, vec![1, 2]),
                node(1, Kind::Text, Role::None, vec![]),
                node(2, Kind::Button, Role::Button, vec![]),
            ],
        };
        assert_eq!(tree.validate(), Ok(()));
    }

    #[test]
    fn rejects_empty_and_misindexed_trees() {
        let empty = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![],
        };
        assert_eq!(empty.validate(), Err(ValidationError::Empty));

        let mismatch = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![node(1, Kind::Container, Role::None, vec![])],
        };
        assert!(matches!(
            mismatch.validate(),
            Err(ValidationError::IdMismatch { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_keys() {
        let mut left = node(1, Kind::Text, Role::None, vec![]);
        left.key = Some(7);
        let mut right = node(2, Kind::Text, Role::None, vec![]);
        right.key = Some(7);
        let tree = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![node(0, Kind::Column, Role::None, vec![1, 2]), left, right],
        };
        assert_eq!(
            tree.validate(),
            Err(ValidationError::DuplicateKey { key: 7 })
        );
    }

    #[test]
    fn rejects_a_table_without_cells() {
        let tree = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![
                node(0, Kind::Table, Role::Table, vec![1]),
                node(1, Kind::Row, Role::Row, vec![]),
            ],
        };
        assert_eq!(
            tree.validate(),
            Err(ValidationError::RowWithoutCells { node: 1 })
        );
    }

    #[test]
    fn rejects_a_tablist_without_a_selected_tab() {
        let tree = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![
                node(0, Kind::TabList, Role::TabList, vec![1]),
                node(1, Kind::Button, Role::Tab, vec![]),
            ],
        };
        assert_eq!(
            tree.validate(),
            Err(ValidationError::SelectedTabCount { node: 0, count: 0 })
        );
    }

    #[test]
    fn rejects_duplicate_requests() {
        let effects = vec![Effect::schedule(1, 10), Effect::schedule(1, 20)];
        assert_eq!(
            validate_effects(&effects, &Limits::default()),
            Err(ValidationError::DuplicateRequest { request: 1 })
        );
    }

    #[test]
    fn rejects_an_empty_operation() {
        let effects = vec![Effect::call(1, "", Vec::new())];
        assert_eq!(
            validate_effects(&effects, &Limits::default()),
            Err(ValidationError::EmptyOperation { request: 1 })
        );
    }

    #[test]
    fn builder_output_is_valid() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Heading).text("Files"))
            .child(Element::new(Kind::Button).text("Refresh"))
            .build();
        assert_eq!(tree.validate(), Ok(()));
    }
}

#[cfg(test)]
mod fail_closed {
    use super::*;
    use crate::element::Element;
    use crate::props::Thickness;
    use crate::tree::NodeState;

    fn context_limits() -> Limits {
        Limits::default()
    }

    fn node(id: u32, kind: Kind, role: Role, children: Vec<u32>) -> Node {
        Node {
            id: crate::ids::NodeId(id),
            key: None,
            kind,
            role,
            state: NodeState::default(),
            props: Props::default(),
            children: children.into_iter().map(crate::ids::NodeId).collect(),
        }
    }

    #[test]
    fn rejects_an_orphan() {
        let tree = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![
                node(0, Kind::Column, Role::None, vec![1]),
                node(1, Kind::Text, Role::None, vec![]),
                node(2, Kind::Text, Role::None, vec![]),
            ],
        };
        assert_eq!(tree.validate(), Err(ValidationError::Orphan { node: 2 }));
    }

    #[test]
    fn rejects_a_shared_node() {
        let tree = Tree {
            root: crate::ids::NodeId(0),
            nodes: vec![
                node(0, Kind::Column, Role::None, vec![1, 2]),
                node(1, Kind::Column, Role::None, vec![3]),
                node(2, Kind::Column, Role::None, vec![3]),
                node(3, Kind::Text, Role::None, vec![]),
            ],
        };
        assert_eq!(
            tree.validate(),
            Err(ValidationError::SharedNode { node: 3 })
        );
    }

    #[test]
    fn rejects_the_depth_limit() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Column).child(Element::new(Kind::Column)))
            .build();
        let limits = Limits {
            max_depth: 1,
            ..context_limits()
        };
        assert_eq!(
            tree.validate_with(&limits),
            Err(ValidationError::TooDeep { depth: 2, max: 1 })
        );
    }

    #[test]
    fn rejects_the_node_limit() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Text))
            .child(Element::new(Kind::Text))
            .build();
        let limits = Limits {
            max_nodes: 2,
            ..context_limits()
        };
        assert_eq!(
            tree.validate_with(&limits),
            Err(ValidationError::TooManyNodes { count: 3, max: 2 })
        );
    }

    #[test]
    fn rejects_the_string_limit() {
        let tree = Element::new(Kind::Text).text("long").build();
        let limits = Limits {
            max_string: 2,
            ..context_limits()
        };
        assert!(matches!(
            tree.validate_with(&limits),
            Err(ValidationError::StringTooLong { .. })
        ));
    }

    #[test]
    fn rejects_a_prop_on_the_wrong_kind() {
        let tree = Element::new(Kind::Text)
            .padding(Thickness::uniform(1.0))
            .build();
        assert!(matches!(
            tree.validate(),
            Err(ValidationError::PropNotApplicable {
                prop: "padding",
                ..
            })
        ));
    }

    #[test]
    fn rejects_autofocus_without_focusable() {
        let tree = Element::new(Kind::Text).autofocus(true).build();
        assert_eq!(
            tree.validate(),
            Err(ValidationError::AutofocusNotFocusable { node: 0 })
        );
    }

    #[test]
    fn rejects_min_greater_than_max() {
        let tree = Element::new(Kind::Container)
            .min_width(10.0)
            .max_width(5.0)
            .build();
        assert_eq!(
            tree.validate(),
            Err(ValidationError::MinGreaterThanMax {
                node: 0,
                axis: "width",
            })
        );
    }

    #[test]
    fn rejects_the_effect_limit() {
        let effects = vec![
            Effect::notify("one"),
            Effect::notify("two"),
            Effect::notify("three"),
        ];
        let limits = Limits {
            max_effects: 2,
            ..context_limits()
        };
        assert_eq!(
            validate_effects(&effects, &limits),
            Err(ValidationError::TooManyEffects { count: 3, max: 2 })
        );
    }

    #[test]
    fn rejects_two_selected_tabs() {
        let tree = Element::new(Kind::TabList)
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("A")
                    .selected(true),
            )
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("B")
                    .selected(true),
            )
            .build();
        assert_eq!(
            tree.validate(),
            Err(ValidationError::SelectedTabCount { node: 0, count: 2 })
        );
    }

    #[test]
    fn rejects_a_non_text_table_cell() {
        let tree = Element::new(Kind::Table)
            .child(Element::new(Kind::Row).child(Element::new(Kind::Button).text("not a cell")))
            .build();
        assert!(matches!(
            tree.validate(),
            Err(ValidationError::RowChildNotText { .. })
        ));
    }

    #[test]
    fn rejects_a_leaf_with_children() {
        let tree = Element::new(Kind::Text)
            .child(Element::new(Kind::Text))
            .build();
        assert!(matches!(
            tree.validate(),
            Err(ValidationError::LeafHasChildren { .. })
        ));
    }

    #[test]
    fn accepts_node_state_without_a_role() {
        let tree = Element::new(Kind::Text)
            .state(NodeState::selected(true))
            .build();
        assert_eq!(tree.validate(), Ok(()));
    }
}
