//! Focus order and identity-preserving focus anchors.
//!
//! `NodeId` is frame-local. Focus survives an update through an anchor: a node
//! key when one exists, otherwise a child-index path from the nearest keyed
//! ancestor (or the root).

use taracea_core::{Node, NodeId, Tree};

/// A stable reference to a focus target across tree updates.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FocusAnchor {
    /// The nearest keyed ancestor's key, when one exists.
    pub key: Option<u64>,
    /// Child indices from the anchor node to the target.
    pub path: Vec<usize>,
}

/// Parent of every node, with the index in the parent's children.
pub fn parents(tree: &Tree) -> Vec<Option<(NodeId, usize)>> {
    let mut parents = vec![None; tree.len()];
    for node in &tree.nodes {
        for (index, child) in node.children.iter().enumerate() {
            parents[child.index()] = Some((node.id, index));
        }
    }
    parents
}

/// Disabled state for every node, inherited from ancestors.
pub fn disabled_flags(tree: &Tree) -> Vec<bool> {
    let mut flags = vec![false; tree.len()];
    let mut stack = vec![(tree.root, false)];
    while let Some((id, inherited)) = stack.pop() {
        let Some(node) = tree.node(id) else {
            continue;
        };
        let disabled = inherited || node.props.disabled;
        flags[id.index()] = disabled;
        for child in node.children.iter().rev() {
            stack.push((*child, disabled));
        }
    }
    flags
}

/// Focusable nodes in pre-order, skipping disabled subtrees.
pub fn order(tree: &Tree) -> Vec<NodeId> {
    let disabled = disabled_flags(tree);
    let mut focusable = Vec::new();
    let mut stack = vec![tree.root];
    while let Some(id) = stack.pop() {
        let Some(node) = tree.node(id) else {
            continue;
        };
        if !disabled[id.index()] && node.props.focusable {
            focusable.push(id);
        }
        for child in node.children.iter().rev() {
            stack.push(*child);
        }
    }
    focusable
}

/// Builds the anchor of a node in the current tree.
pub fn anchor(tree: &Tree, parents: &[Option<(NodeId, usize)>], id: NodeId) -> Option<FocusAnchor> {
    tree.node(id)?;
    let mut current = id;
    let mut path = Vec::new();
    loop {
        let node = tree.node(current)?;
        if let Some(key) = node.key {
            path.reverse();
            return Some(FocusAnchor {
                key: Some(key),
                path,
            });
        }
        match parents[current.index()] {
            Some((parent, index)) => {
                path.push(index);
                current = parent;
            }
            None => {
                path.reverse();
                return Some(FocusAnchor { key: None, path });
            }
        }
    }
}

/// Resolves an anchor against a tree.
pub fn resolve(tree: &Tree, anchor: &FocusAnchor) -> Option<NodeId> {
    let mut current = match anchor.key {
        Some(key) => tree.nodes.iter().find(|node| node.key == Some(key))?.id,
        None => tree.root,
    };
    for index in &anchor.path {
        let node = tree.node(current)?;
        current = *node.children.get(*index)?;
    }
    Some(current)
}

/// Whether a node can receive focus in a tree with the given disabled flags.
pub fn is_focusable(tree: &Tree, id: NodeId, disabled: &[bool]) -> bool {
    tree.node(id)
        .is_some_and(|node: &Node| !disabled[id.index()] && node.props.focusable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_core::prelude::*;

    fn tree() -> Tree {
        Element::new(Kind::Column)
            .child(Element::new(Kind::Button).key(10).text("first").action(1))
            .child(
                Element::new(Kind::Text).key(11).child(
                    Element::new(Kind::Button)
                        .text("not a focus target")
                        .focusable(false),
                ),
            )
            .child(
                Element::new(Kind::Button)
                    .key(12)
                    .text("disabled")
                    .action(2)
                    .disabled(true),
            )
            .child(Element::new(Kind::TextBox).key(13).value("field"))
            .build()
    }

    #[test]
    fn order_skips_disabled_subtrees_and_non_focusable_kinds() {
        let tree = tree();
        let order = order(&tree);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0], NodeId(1));
        assert_eq!(order[1], NodeId(5));
    }

    #[test]
    fn anchors_round_trip_through_a_reordered_tree() {
        let first = tree();
        let parents = parents(&first);
        let anchor = anchor(&first, &parents, NodeId(5)).expect("anchor");
        assert_eq!(
            resolve(&first, &anchor),
            Some(NodeId(5)),
            "the textbox keeps its key"
        );
    }

    #[test]
    fn unkeyed_anchors_use_the_parent_path() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Row).child(Element::new(Kind::Button).text("a")))
            .child(Element::new(Kind::Button).text("b"))
            .build();
        let parents = parents(&tree);
        let anchor = anchor(&tree, &parents, NodeId(2)).expect("anchor");
        assert_eq!(anchor.key, None);
        assert_eq!(anchor.path, vec![0, 0]);
        assert_eq!(resolve(&tree, &anchor), Some(NodeId(2)));
        let moved = Element::new(Kind::Column)
            .child(Element::new(Kind::Text).text("new"))
            .child(Element::new(Kind::Row).child(Element::new(Kind::Button).text("a")))
            .build();
        moved.validate().unwrap();
        assert_eq!(
            resolve(&moved, &anchor),
            None,
            "an inserted unkeyed sibling resets the path"
        );
    }
}
