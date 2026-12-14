//! A deterministic host for tests and conformance.
//!
//! It consumes the semantic tree, validates every update, computes the shared
//! geometry and emits the logical command sequence: create, update, remove,
//! bounds, text and paint. Focus and scrolling arrive with the host phases.

use std::collections::HashMap;
use std::fmt;

use taracea_core::prelude::*;
use taracea_layout::{
    Layout, LayoutError, LayoutRequest, MonospaceMetrics, Rect, TextLine, compute_validated,
};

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
    /// One committed frame.
    Paint,
}

/// The first invalid update, effect list or layout.
#[derive(Clone, PartialEq, Debug)]
pub enum HostError {
    /// The tree failed validation.
    Tree(ValidationError),
    /// The effect list failed validation.
    Effects(ValidationError),
    /// The shared layout engine rejected the tree or the metrics.
    Layout(LayoutError),
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Effects(error) => write!(f, "invalid effects: {error}"),
            Self::Layout(error) => write!(f, "invalid layout: {error}"),
        }
    }
}

impl std::error::Error for HostError {}

/// A headless host that owns the last tree, layout and trace.
#[derive(Clone, Debug)]
pub struct HeadlessHost {
    context: Context,
    limits: Limits,
    metrics: MonospaceMetrics,
    tree: Option<Tree>,
    layout: Option<Layout>,
    effects: Effects,
    trace: Vec<Command>,
    scratch: Vec<Command>,
}

impl HeadlessHost {
    /// Creates a host with the V1 limits and the context's cell metrics.
    #[must_use]
    pub fn new(context: Context) -> Self {
        Self::with_limits(context, Limits::default())
    }

    /// Creates a host with custom limits and the context's cell metrics.
    #[must_use]
    pub fn with_limits(context: Context, limits: Limits) -> Self {
        let metrics = context
            .cell
            .map_or_else(MonospaceMetrics::default, MonospaceMetrics::new);
        Self::with_limits_and_metrics(context, limits, metrics)
    }

    /// Creates a host with explicit shaping metrics.
    #[must_use]
    pub fn with_metrics(context: Context, metrics: MonospaceMetrics) -> Self {
        Self::with_limits_and_metrics(context, Limits::default(), metrics)
    }

    /// Creates a host with custom limits and shaping metrics.
    #[must_use]
    pub fn with_limits_and_metrics(
        context: Context,
        limits: Limits,
        metrics: MonospaceMetrics,
    ) -> Self {
        Self {
            context,
            limits,
            metrics,
            tree: None,
            layout: None,
            effects: Effects::none(),
            trace: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// The context used for every `view` and `update`.
    #[must_use]
    pub const fn context(&self) -> &Context {
        &self.context
    }

    /// The shaping metrics used by the shared engine.
    #[must_use]
    pub const fn metrics(&self) -> MonospaceMetrics {
        self.metrics
    }

    /// The last mounted tree.
    #[must_use]
    pub const fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The geometry of the last mounted tree.
    #[must_use]
    pub const fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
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
    /// When the tree is byte-for-byte equal and the viewport has not changed,
    /// the host reuses the previous geometry and only rebuilds the per-frame
    /// bounds, text and paint commands. The metrics are fixed at construction,
    /// so they cannot invalidate the cached layout.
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

        let same_tree = self.tree.as_ref() == Some(&update.tree);
        let reusable = same_tree
            && self
                .layout
                .as_ref()
                .is_some_and(|layout| layout.viewport == self.context.viewport);

        if reusable {
            let layout = self.layout.as_ref().expect("checked above");
            let mut trace = std::mem::take(&mut self.scratch);
            trace.clear();
            push_geometry(&update.tree, layout, &mut trace);
            trace.push(Command::Paint);

            self.scratch = std::mem::replace(&mut self.trace, trace);
            self.tree = Some(update.tree);
            self.effects = update.effects;
            return Ok(&self.trace);
        }

        let layout = compute_validated(LayoutRequest {
            tree: &update.tree,
            viewport: self.context.viewport,
            metrics: &self.metrics,
        })
        .map_err(HostError::Layout)?;

        let mut trace = std::mem::take(&mut self.scratch);
        trace.clear();
        match &self.tree {
            Some(previous) => diff(previous, &update.tree, &mut trace),
            None => create_all(&update.tree, &mut trace),
        }
        push_geometry(&update.tree, &layout, &mut trace);
        trace.push(Command::Paint);

        self.tree = Some(update.tree);
        self.layout = Some(layout);
        self.effects = update.effects;
        self.scratch = std::mem::replace(&mut self.trace, trace);
        Ok(&self.trace)
    }
}

fn push_geometry(tree: &Tree, layout: &Layout, trace: &mut Vec<Command>) {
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

fn create_all(tree: &Tree, trace: &mut Vec<Command>) {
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

fn parent_map(tree: &Tree) -> ParentMap {
    let mut parent: ParentMap = vec![None; tree.nodes.len()];
    for node in &tree.nodes {
        for (index, child) in node.children.iter().enumerate() {
            parent[child.index()] = Some((node.id, index));
        }
    }
    parent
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
        assert_eq!(trace.len(), 9);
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
        assert!(matches!(trace[3], Command::Bounds { node: 0, .. }));
        assert!(matches!(trace[6], Command::Text { node: 1, .. }));
        assert_eq!(trace[8], Command::Paint);
        assert!(host.layout().is_some());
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
        assert!(
            trace
                .iter()
                .any(|command| matches!(command, Command::Bounds { .. }))
        );
        assert!(
            trace
                .iter()
                .any(|command| matches!(command, Command::Text { .. }))
        );
        assert_eq!(trace.last(), Some(&Command::Paint));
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
        assert!(
            !trace
                .iter()
                .any(|command| matches!(command, Command::Create { .. } | Command::Remove { .. }))
        );
        assert_eq!(trace.last(), Some(&Command::Paint));
    }

    #[test]
    fn an_effects_only_update_reuses_geometry() {
        struct EffectsOnly {
            element: Element,
        }

        impl App for EffectsOnly {
            fn init(_context: &Context) -> Self {
                Self {
                    element: Element::new(Kind::Column)
                        .child(Element::new(Kind::Text).text("stable")),
                }
            }

            fn view(&self, _context: &Context) -> Element {
                self.element.clone()
            }

            fn update(&mut self, _event: Event, _context: &Context) -> Effects {
                Effects::none().with(Effect::notify("tick"))
            }
        }

        let context = context();
        let mut app = EffectsOnly::init(&context);
        let mut host = HeadlessHost::new(context);
        host.mount(&app).unwrap();
        let rects = host.layout().unwrap().rects.clone();

        let trace = host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert!(!trace.iter().any(|command| matches!(
            command,
            Command::Create { .. } | Command::Remove { .. } | Command::Update { .. }
        )));
        assert!(
            trace
                .iter()
                .any(|command| matches!(command, Command::Bounds { .. }))
        );
        assert!(
            trace
                .iter()
                .any(|command| matches!(command, Command::Text { .. }))
        );
        assert_eq!(trace.last(), Some(&Command::Paint));
        assert_eq!(host.layout().unwrap().rects, rects);
        assert_eq!(host.effects().len(), 1);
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
        assert_eq!(trace[0], Command::Remove { node: 2 });
        assert_eq!(trace.last(), Some(&Command::Paint));
        assert!(
            !trace
                .iter()
                .any(|command| matches!(command, Command::Create { .. }))
        );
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
