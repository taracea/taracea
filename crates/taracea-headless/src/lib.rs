//! A deterministic tree host for tests and conformance.
//!
//! It consumes the semantic tree, validates every update and emits the logical
//! create/update/remove/paint sequence. Geometry, focus and scrolling arrive with
//! the layout and host phases; this host is the Phase 1 subset.

use std::collections::HashMap;
use std::fmt;

use taracea_core::prelude::*;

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
    /// One committed frame.
    Paint,
}

/// The first invalid update or effect list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HostError {
    /// The tree failed validation.
    Tree(ValidationError),
    /// The effect list failed validation.
    Effects(ValidationError),
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Effects(error) => write!(f, "invalid effects: {error}"),
        }
    }
}

impl std::error::Error for HostError {}

/// A headless host that owns the last tree and trace.
#[derive(Clone, Debug)]
pub struct HeadlessHost {
    context: Context,
    limits: Limits,
    tree: Option<Tree>,
    effects: Effects,
    trace: Vec<Command>,
}

impl HeadlessHost {
    /// Creates a host with the V1 limits.
    #[must_use]
    pub fn new(context: Context) -> Self {
        Self::with_limits(context, Limits::default())
    }

    /// Creates a host with custom limits.
    #[must_use]
    pub fn with_limits(context: Context, limits: Limits) -> Self {
        Self {
            context,
            limits,
            tree: None,
            effects: Effects::none(),
            trace: Vec::new(),
        }
    }

    /// The context used for every `view` and `update`.
    #[must_use]
    pub const fn context(&self) -> &Context {
        &self.context
    }

    /// The last mounted tree.
    #[must_use]
    pub const fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The effects produced by the last update.
    #[must_use]
    pub const fn effects(&self) -> &Effects {
        &self.effects
    }

    /// The last logical trace.
    #[must_use]
    pub fn trace(&self) -> &[Command] {
        &self.trace
    }

    /// Mounts the first tree from an app's current view.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree.
    pub fn mount<A: App>(&mut self, app: &A) -> Result<&[Command], HostError> {
        let update = Update::new(app.view(&self.context).build(), Effects::none());
        self.apply(update)
    }

    /// Applies one event and mounts the next tree.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree or effect list.
    pub fn dispatch<A: App>(&mut self, app: &mut A, event: Event) -> Result<&[Command], HostError> {
        let update = app.update_to_tree(event, &self.context);
        self.apply(update)
    }

    /// Applies one update, validates it, diffs it and records the trace.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree or effect list.
    pub fn apply(&mut self, update: Update) -> Result<&[Command], HostError> {
        update
            .tree
            .validate_with(&self.limits)
            .map_err(HostError::Tree)?;
        update
            .effects
            .validate_with(&self.limits)
            .map_err(HostError::Effects)?;

        let mut trace = Vec::new();
        match &self.tree {
            Some(previous) => diff(previous, &update.tree, &mut trace),
            None => create_all(&update.tree, &mut trace),
        }
        trace.push(Command::Paint);

        self.tree = Some(update.tree);
        self.effects = update.effects;
        self.trace = trace;
        Ok(&self.trace)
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
    let mut parent: ParentMap = vec![None; tree.nodes.len()];
    for node in &tree.nodes {
        for (index, child) in node.children.iter().enumerate() {
            parent[child.index()] = Some((node.id, index));
        }
    }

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

fn create_all(tree: &Tree, trace: &mut Vec<Command>) {
    let identities = identities(tree);
    for node in &tree.nodes {
        let (parent, index) = match identities.parent[node.id.index()] {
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

fn diff(previous: &Tree, next: &Tree, trace: &mut Vec<Command>) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    struct Static {
        element: Element,
    }

    impl App for Static {
        fn init(_context: &Context) -> Self {
            Self {
                element: Element::new(Kind::Column)
                    .child(Element::new(Kind::Text).text("one"))
                    .child(Element::new(Kind::Button).text("two")),
            }
        }

        fn view(&self, _context: &Context) -> Element {
            self.element.clone()
        }

        fn update(&mut self, _event: Event, _context: &Context) -> Effects {
            Effects::none()
        }
    }

    #[test]
    fn mounts_in_pre_order() {
        let context = context();
        let app = Static::init(&context);
        let mut host = HeadlessHost::new(context);
        let trace = host.mount(&app).unwrap();
        assert_eq!(trace.len(), 4);
        assert!(matches!(
            trace[0],
            Command::Create {
                node: 0,
                parent: None,
                index: 0,
                kind: Kind::Column,
            }
        ));
        assert!(matches!(
            trace[1],
            Command::Create {
                node: 1,
                parent: Some(0),
                index: 0,
                kind: Kind::Text,
            }
        ));
        assert_eq!(trace[3], Command::Paint);
    }

    #[test]
    fn updates_changed_props() {
        struct Counter {
            element: Element,
        }

        impl App for Counter {
            fn init(_context: &Context) -> Self {
                Self {
                    element: Element::new(Kind::Text).text("0"),
                }
            }

            fn view(&self, _context: &Context) -> Element {
                self.element.clone()
            }

            fn update(&mut self, _event: Event, _context: &Context) -> Effects {
                self.element = Element::new(Kind::Text).text("1");
                Effects::none()
            }
        }

        let context = context();
        let mut app = Counter::init(&context);
        let mut host = HeadlessHost::new(context);
        host.mount(&app).unwrap();
        let trace = host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert!(matches!(
            trace[0],
            Command::Update {
                node: 0,
                role: Role::None,
                ..
            }
        ));
        assert_eq!(trace[1], Command::Paint);
    }

    #[test]
    fn keyed_move_does_not_create_or_remove() {
        struct Mover {
            first: bool,
        }

        impl App for Mover {
            fn init(_context: &Context) -> Self {
                Self { first: true }
            }

            fn view(&self, _context: &Context) -> Element {
                let a = Element::new(Kind::Text).key(1).text("a");
                let b = Element::new(Kind::Text).key(2).text("b");
                if self.first {
                    Element::new(Kind::Column).child(a).child(b)
                } else {
                    Element::new(Kind::Column).child(b).child(a)
                }
            }

            fn update(&mut self, _event: Event, _context: &Context) -> Effects {
                self.first = !self.first;
                Effects::none()
            }
        }

        let context = context();
        let mut app = Mover::init(&context);
        let mut host = HeadlessHost::new(context);
        host.mount(&app).unwrap();
        let trace = host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert_eq!(trace, &[Command::Paint]);
    }

    #[test]
    fn rejects_an_invalid_tree() {
        struct Broken;

        impl App for Broken {
            fn init(_context: &Context) -> Self {
                Self
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Text).child(Element::new(Kind::Text))
            }

            fn update(&mut self, _event: Event, _context: &Context) -> Effects {
                Effects::none()
            }
        }

        let context = context();
        let app = Broken;
        let mut host = HeadlessHost::new(context);
        assert!(matches!(host.mount(&app), Err(HostError::Tree(_))));
    }
}

#[cfg(test)]
mod diff_tests {
    use super::*;

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    struct Toggle {
        show: bool,
    }

    impl App for Toggle {
        fn init(_context: &Context) -> Self {
            Self { show: true }
        }

        fn view(&self, _context: &Context) -> Element {
            let mut root =
                Element::new(Kind::Column).child(Element::new(Kind::Text).key(1).text("a"));
            if self.show {
                root = root.child(Element::new(Kind::Text).key(2).text("b"));
            }
            root
        }

        fn update(&mut self, _event: Event, _context: &Context) -> Effects {
            self.show = false;
            Effects::none()
        }
    }

    #[test]
    fn removes_a_missing_keyed_child() {
        let context = context();
        let mut app = Toggle::init(&context);
        let mut host = HeadlessHost::new(context);
        host.mount(&app).unwrap();
        let trace = host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert_eq!(trace, &[Command::Remove { node: 2 }, Command::Paint]);
    }

    struct BadEffects;

    impl App for BadEffects {
        fn init(_context: &Context) -> Self {
            Self
        }

        fn view(&self, _context: &Context) -> Element {
            Element::new(Kind::Text).text("x")
        }

        fn update(&mut self, _event: Event, _context: &Context) -> Effects {
            Effects::none()
                .with(Effect::schedule(1, 10))
                .with(Effect::schedule(1, 20))
        }
    }

    #[test]
    fn rejects_duplicate_request_ids() {
        let context = context();
        let mut app = BadEffects;
        let mut host = HeadlessHost::new(context);
        host.mount(&app).unwrap();
        assert!(matches!(
            host.dispatch(&mut app, Event::activate(NodeId(0))),
            Err(HostError::Effects(_))
        ));
    }
}
