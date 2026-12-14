//! A deterministic host for tests and conformance.
//!
//! It consumes the semantic tree, validates every update, computes the shared
//! geometry and emits the logical command sequence: create, update, remove,
//! bounds, text and paint. Focus and scrolling arrive with the host phases.

use std::fmt;

use taracea_core::prelude::*;
use taracea_host_core::{create_all, diff, push_geometry, push_theme};
use taracea_layout::{Layout, LayoutError, LayoutRequest, MonospaceMetrics, compute_validated};

pub use taracea_host_core::Command;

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
    resolved_theme: Option<(Theme, ColorProfile)>,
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
            resolved_theme: None,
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

    /// Mounts the first tree from an app's initial update.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree.
    pub fn mount<A: App>(&mut self, app: &mut A) -> Result<&[Command], HostError> {
        let update = app.start_update(&self.context);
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
            push_theme(
                self.context.theme,
                self.context.color,
                &mut self.resolved_theme,
                &mut trace,
            );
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
        push_theme(
            self.context.theme,
            self.context.color,
            &mut self.resolved_theme,
            &mut trace,
        );
        trace.push(Command::Paint);

        self.tree = Some(update.tree);
        self.layout = Some(layout);
        self.effects = update.effects;
        self.scratch = std::mem::replace(&mut self.trace, trace);
        Ok(&self.trace)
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
        let mut app = Static::init(&context);
        let mut host = HeadlessHost::new(context);
        let trace = host.mount(&mut app).unwrap();
        assert_eq!(trace.len(), 10);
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
        assert!(matches!(trace[8], Command::Theme { .. }));
        assert_eq!(trace[9], Command::Paint);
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
        host.mount(&mut app).unwrap();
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
        host.mount(&mut app).unwrap();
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
        host.mount(&mut app).unwrap();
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
        let mut app = Broken;
        let mut host = HeadlessHost::new(context);
        assert!(matches!(host.mount(&mut app), Err(HostError::Tree(_))));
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
        host.mount(&mut app).unwrap();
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
        host.mount(&mut app).unwrap();
        assert!(matches!(
            host.dispatch(&mut app, Event::activate(NodeId(0))),
            Err(HostError::Effects(_))
        ));
    }
}
