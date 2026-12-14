//! Shared host machinery: the logical command trace and identity diffing.
//!
//! Every medium emits the same command sequence for the same tree and input.
//! [`Command`] is that sequence; [`diff`], [`create_all`] and [`push_geometry`]
//! build it from a validated tree and its shared layout. The terminal host and
//! the headless host use this crate so their traces cannot drift.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub mod focus;
pub mod paste;
pub mod scroll;

use std::collections::HashMap;

use taracea_core::prelude::*;
use taracea_layout::{Layout, Rect, TextLine};

/// The embedder's operation seam.
///
/// The host forwards a [`CallRequest`] and delivers the returned [`Outcome`] as
/// a `result` event. Which operations exist, how payloads are encoded and who
/// may call them are the embedder's decisions; this trait only names the seam.
pub trait Broker {
    /// Executes one request. The host enforces correlation and delivers the
    /// outcome once.
    fn call(&self, request: &CallRequest) -> Outcome;
}

/// One logical host command.
#[derive(Clone, PartialEq, Debug)]
pub enum Command {
    /// A node was created.
    Create {
        /// Frame-local node id.
        node: u32,
        /// Parent id, or `None` for the root.
        parent: Option<u32>,
        /// Index in the parent's children.
        index: usize,
        /// Primitive kind.
        kind: Kind,
    },
    /// Semantic props, role or state changed.
    Update {
        /// Frame-local node id.
        node: u32,
        /// Accessibility role.
        role: Role,
        /// Accessibility state.
        state: NodeState,
        /// Semantic props.
        props: Props,
    },
    /// A node was removed.
    Remove {
        /// Frame-local node id.
        node: u32,
    },
    /// A node's logical rectangle from the shared engine.
    Bounds {
        /// Frame-local node id.
        node: u32,
        /// Logical rectangle in viewport units.
        rect: Rect,
    },
    /// A text node's logical line boxes.
    Text {
        /// Frame-local node id.
        node: u32,
        /// Logical line boxes and byte ranges.
        lines: Vec<TextLine>,
        /// A line is wider than the box or the text is taller than it.
        overflow: bool,
    },
    /// Host focus changed.
    Focus {
        /// Frame-local node id, or `None` when focus was cleared.
        node: Option<u32>,
    },
    /// A scroll container's offset changed.
    Scroll {
        /// Frame-local node id.
        node: u32,
        /// Horizontal offset in logical units.
        x: f32,
        /// Vertical offset in logical units.
        y: f32,
    },
    /// The host resolved a different theme or color profile.
    Theme {
        /// Resolved theme.
        theme: Theme,
        /// Resolved color profile.
        color: ColorProfile,
    },
    /// One committed frame.
    Paint,
}

/// The semantic color tokens every host resolves.
///
/// Apps name roles, states and structure; they never choose a color. Each host
/// maps these tokens through its theme and color profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Token {
    /// Page or background.
    Surface = 0,
    /// Cards and raised panels.
    SurfaceRaised,
    /// Primary text.
    Text,
    /// Secondary text.
    TextMuted,
    /// Selection, active tab and primary action.
    Accent,
    /// Text drawn on [`Token::Accent`].
    AccentText,
    /// Errors and destructive actions.
    Danger,
    /// The focus ring.
    Focus,
    /// Text selection.
    Selection,
    /// Disabled content.
    Disabled,
}

impl Token {
    /// Every token, in declaration order.
    pub const ALL: [Self; 10] = [
        Self::Surface,
        Self::SurfaceRaised,
        Self::Text,
        Self::TextMuted,
        Self::Accent,
        Self::AccentText,
        Self::Danger,
        Self::Focus,
        Self::Selection,
        Self::Disabled,
    ];

    /// Stable index used by a palette table.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Surface => "surface",
            Self::SurfaceRaised => "surface_raised",
            Self::Text => "text",
            Self::TextMuted => "text_muted",
            Self::Accent => "accent",
            Self::AccentText => "accent_text",
            Self::Danger => "danger",
            Self::Focus => "focus",
            Self::Selection => "selection",
            Self::Disabled => "disabled",
        }
    }
}

/// Emits one `theme` command when the resolved theme or profile changed.
pub fn push_theme(
    theme: Theme,
    color: ColorProfile,
    last: &mut Option<(Theme, ColorProfile)>,
    trace: &mut Vec<Command>,
) {
    if *last != Some((theme, color)) {
        trace.push(Command::Theme { theme, color });
        *last = Some((theme, color));
    }
}

/// Emits `remove`, `create` and `update` commands for two consecutive trees.
///
/// Identity is the node key when present, otherwise the position under the
/// parent. A keyed node that moves is neither removed nor created; its host
/// state survives.
pub fn diff(previous: &Tree, next: &Tree, trace: &mut Vec<Command>) {
    let previous_ids = identities(previous);
    let next_ids = identities(next);

    for (node, identity) in previous.nodes.iter().zip(&previous_ids.ids).rev() {
        if !next_ids.map.contains_key(identity) {
            trace.push(Command::Remove { node: node.id.0 });
        }
    }

    for (node, identity) in next.nodes.iter().zip(&next_ids.ids) {
        if !previous_ids.map.contains_key(identity) {
            let (parent, index) = match next_ids.parent[node.id.index()] {
                Some((parent, index)) => (Some(parent.0), index),
                None => (None, 0),
            };
            trace.push(Command::Create {
                node: node.id.0,
                parent,
                index,
                kind: node.kind,
            });
        }
    }

    for (node, identity) in next.nodes.iter().zip(&next_ids.ids) {
        if let Some(previous_id) = previous_ids.map.get(identity) {
            let old = &previous.nodes[previous_id.index()];
            if old.role != node.role || old.state != node.state || old.props != node.props {
                trace.push(Command::Update {
                    node: node.id.0,
                    role: node.role,
                    state: node.state,
                    props: node.props.clone(),
                });
            }
        }
    }
}

/// Emits a `create` for every node, in pre-order.
pub fn create_all(tree: &Tree, trace: &mut Vec<Command>) {
    let parent = parent_map(tree);
    for node in &tree.nodes {
        let (parent, index) = match parent[node.id.index()] {
            Some((parent, index)) => (Some(parent.0), index),
            None => (None, 0),
        };
        trace.push(Command::Create {
            node: node.id.0,
            parent,
            index,
            kind: node.kind,
        });
    }
}

/// Emits `bounds` and `text` commands for a tree and its layout.
pub fn push_geometry(tree: &Tree, layout: &Layout, trace: &mut Vec<Command>) {
    for (node, rect) in tree.nodes.iter().zip(&layout.rects) {
        trace.push(Command::Bounds {
            node: node.id.0,
            rect: *rect,
        });
    }
    for block in &layout.text {
        trace.push(Command::Text {
            node: block.node.0,
            lines: block.lines.clone(),
            overflow: block.overflow,
        });
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Identity {
    Key(u64),
    Position {
        parent: Option<Box<Identity>>,
        index: usize,
    },
}

type IdentityMap = HashMap<Identity, NodeId>;
type ParentMap = Vec<Option<(NodeId, usize)>>;

struct IdentityTree {
    ids: Vec<Identity>,
    map: IdentityMap,
    parent: ParentMap,
}

fn identities(tree: &Tree) -> IdentityTree {
    let parent = parent_map(tree);

    let mut ids: Vec<Identity> = Vec::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        let identity = if let Some(key) = node.key {
            Identity::Key(key)
        } else {
            match parent[node.id.index()] {
                Some((parent_id, index)) => Identity::Position {
                    parent: Some(Box::new(ids[parent_id.index()].clone())),
                    index,
                },
                None => Identity::Position {
                    parent: None,
                    index: 0,
                },
            }
        };
        ids.push(identity);
    }

    let map: IdentityMap = ids
        .iter()
        .cloned()
        .zip(tree.nodes.iter().map(|node| node.id))
        .collect();
    IdentityTree { ids, map, parent }
}

fn parent_map(tree: &Tree) -> ParentMap {
    let mut parent: ParentMap = vec![None; tree.nodes.len()];
    for node in &tree.nodes {
        for (index, child) in node.children.iter().enumerate() {
            parent[child.index()] = Some((node.id, index));
        }
    }
    parent
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(order: [u64; 2]) -> Tree {
        Element::new(Kind::Column)
            .child(Element::new(Kind::Text).key(order[0]).text("a"))
            .child(Element::new(Kind::Text).key(order[1]).text("b"))
            .build()
    }

    #[test]
    fn moving_keyed_nodes_is_not_a_create_or_remove() {
        let before = tree([1, 2]);
        let after = tree([2, 1]);
        let mut trace = Vec::new();
        diff(&before, &after, &mut trace);
        assert!(
            !trace
                .iter()
                .any(|command| matches!(command, Command::Create { .. } | Command::Remove { .. }))
        );
    }

    #[test]
    fn changed_props_emit_an_update() {
        let before = Element::new(Kind::Column)
            .child(Element::new(Kind::Text).key(1).text("a"))
            .build();
        let after = Element::new(Kind::Column)
            .child(Element::new(Kind::Text).key(1).text("b"))
            .build();
        let mut trace = Vec::new();
        diff(&before, &after, &mut trace);
        assert!(matches!(trace.as_slice(), [Command::Update { .. }]));
    }

    #[test]
    fn a_removed_key_emits_a_remove_in_reverse_pre_order() {
        let before = tree([1, 2]);
        let after = Element::new(Kind::Column)
            .child(Element::new(Kind::Text).key(1).text("a"))
            .build();
        let mut trace = Vec::new();
        diff(&before, &after, &mut trace);
        assert_eq!(trace, vec![Command::Remove { node: 2 }]);
    }

    #[test]
    fn tokens_have_stable_names_and_indices() {
        for (index, token) in Token::ALL.iter().enumerate() {
            assert_eq!(token.index(), index);
        }
        assert_eq!(Token::SurfaceRaised.as_str(), "surface_raised");
        assert_eq!(Token::AccentText.as_str(), "accent_text");
    }

    #[test]
    fn theme_commands_are_emitted_only_on_change() {
        let mut last = None;
        let mut trace = Vec::new();
        push_theme(
            Theme::Terminal,
            ColorProfile::Ansi256,
            &mut last,
            &mut trace,
        );
        push_theme(
            Theme::Terminal,
            ColorProfile::Ansi256,
            &mut last,
            &mut trace,
        );
        push_theme(Theme::Dark, ColorProfile::Truecolor, &mut last, &mut trace);
        assert_eq!(
            trace,
            vec![
                Command::Theme {
                    theme: Theme::Terminal,
                    color: ColorProfile::Ansi256
                },
                Command::Theme {
                    theme: Theme::Dark,
                    color: ColorProfile::Truecolor
                },
            ]
        );
    }

    #[test]
    fn a_broker_owns_the_payload() {
        struct Echo;
        impl Broker for Echo {
            fn call(&self, request: &CallRequest) -> Outcome {
                Outcome::Ok(request.params.clone())
            }
        }
        let request = CallRequest {
            request: 7,
            op: "demo.echo".to_owned(),
            params: b"opaque".to_vec(),
        };
        assert_eq!(Echo.call(&request), Outcome::Ok(b"opaque".to_vec()));
    }
}
