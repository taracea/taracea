//! A DOM-oriented snapshot host for Taracea.
//!
//! The host keeps the same tree, focus, edit and scroll state as the terminal
//! host and emits a serializable frame that a browser mirrors into absolutely
//! positioned DOM. This first slice runs the app on the server; the browser only
//! receives the semantic tree, geometry and resolved semantics. The final web
//! host will run the same wasm artifact in the browser with `jco`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

use std::fmt;

use serde::Serialize;
use taracea_core::prelude::*;
use taracea_host_core::focus::{self, FocusAnchor};
use taracea_host_core::scroll::{self, ScrollWindow};
use taracea_host_core::{Broker, Command, Token, create_all, diff, push_geometry, push_theme};
use taracea_layout::{Layout, LayoutRequest, SnappedLayout, compute_validated, snap_pixels};

mod metrics;

pub use metrics::MeasuredMetrics;

/// The default cell, used when the browser supplies no measured metrics.
pub const CELL: CellMetrics = CellMetrics::new(8.0, 16.0);

/// Lines moved by one wheel notch.
const WHEEL_ROWS: i32 = 3;
const WHEEL_COLS: i32 = 4;

/// Why the web host rejected a context or update.
#[derive(Clone, Debug, PartialEq)]
pub enum WebError {
    /// The context is not for a browser or desktop medium.
    NotWeb,
    /// The viewport is not a finite, positive size.
    Viewport {
        /// Requested width.
        width: f32,
        /// Requested height.
        height: f32,
    },
    /// The produced tree is invalid.
    Tree(ValidationError),
    /// The produced effect list is invalid.
    Effects(ValidationError),
    /// The shared layout engine rejected the tree or the metrics.
    Layout(taracea_layout::LayoutError),
    /// Calls kept producing new calls past the synchronous budget.
    EffectLoop,
}

impl fmt::Display for WebError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWeb => f.write_str("the web host needs a web or desktop context"),
            Self::Viewport { width, height } => {
                write!(f, "invalid viewport: {width} x {height}")
            }
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Effects(error) => write!(f, "invalid effects: {error}"),
            Self::Layout(error) => write!(f, "layout: {error}"),
            Self::EffectLoop => f.write_str("effects kept producing calls"),
        }
    }
}

impl std::error::Error for WebError {}

#[derive(Clone, Debug)]
struct EditState {
    anchor: FocusAnchor,
    text: String,
    caret: usize,
    selection_anchor: usize,
    /// Snapshot taken when a composition starts.
    composition: Option<Composition>,
}

impl EditState {
    /// The selected byte range, when the anchor and the caret differ.
    fn selection(&self) -> Option<(usize, usize)> {
        if self.selection_anchor == self.caret {
            None
        } else {
            Some((
                self.selection_anchor.min(self.caret),
                self.selection_anchor.max(self.caret),
            ))
        }
    }

    fn delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.selection() else {
            return false;
        };
        self.text.replace_range(start..end, "");
        self.caret = start;
        self.selection_anchor = start;
        true
    }
}

#[derive(Clone, Debug)]
struct Composition {
    text: String,
    caret: usize,
}

/// A browser host owning the committed tree, geometry, focus and edit state.
#[derive(Clone, Debug)]
pub struct WebHost {
    context: Context,
    metrics: MeasuredMetrics,
    cell: CellMetrics,
    tree: Option<Tree>,
    layout: Option<Layout>,
    snapped: Option<SnappedLayout>,
    focus: Option<NodeId>,
    hover: Option<NodeId>,
    pointer: Option<(f32, f32)>,
    edit: Option<EditState>,
    scroll: Vec<ScrollWindow>,
    effects: Effects,
    events: Vec<Event>,
    trace: Vec<Command>,
    scratch: Vec<Command>,
    effect_queue: Vec<Effect>,
    capture_effects: bool,
    palette: Palette,
    resolved_theme: Option<(Theme, ColorProfile)>,
    revision: u64,
}

impl WebHost {
    /// Creates a browser host.
    ///
    /// # Errors
    ///
    /// Returns an error for a non-web context or an empty viewport.
    pub fn new(context: Context) -> Result<Self, WebError> {
        Self::with_metrics(context, MeasuredMetrics::monospace(CELL))
    }

    /// Creates a browser host with metrics measured by the browser.
    ///
    /// # Errors
    ///
    /// Returns an error for a non-web context or an empty viewport.
    pub fn with_metrics(context: Context, metrics: MeasuredMetrics) -> Result<Self, WebError> {
        if !matches!(context.platform, Platform::Web | Platform::Desktop) {
            return Err(WebError::NotWeb);
        }
        validate_viewport(context.viewport)?;
        let cell = metrics.cell();
        Ok(Self {
            metrics,
            cell,
            palette: Palette::resolve(context.theme),
            context,
            tree: None,
            layout: None,
            snapped: None,
            focus: None,
            hover: None,
            pointer: None,
            edit: None,
            scroll: Vec::new(),
            effects: Effects::none(),
            events: Vec::new(),
            trace: Vec::new(),
            scratch: Vec::new(),
            effect_queue: Vec::new(),
            capture_effects: false,
            resolved_theme: None,
            revision: 0,
        })
    }

    /// The context passed to every `view` and `update`.
    #[must_use]
    pub const fn context(&self) -> &Context {
        &self.context
    }

    /// The effects of the last update.
    #[must_use]
    pub const fn effects(&self) -> &Effects {
        &self.effects
    }

    /// The focused node in the current tree.
    #[must_use]
    pub const fn focused(&self) -> Option<NodeId> {
        self.focus
    }

    /// The last committed tree.
    #[must_use]
    pub const fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The last committed logical geometry.
    #[must_use]
    pub const fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }

    /// The last committed snapped geometry.
    #[must_use]
    pub const fn snapped(&self) -> Option<&SnappedLayout> {
        self.snapped.as_ref()
    }

    /// The node currently under the pointer.
    #[must_use]
    pub const fn hovered(&self) -> Option<NodeId> {
        self.hover
    }

    /// The last committed command trace.
    #[must_use]
    pub fn trace(&self) -> &[Command] {
        &self.trace
    }

    /// A monotonic counter of committed frames.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Installs shaping metrics without recomputing geometry.
    ///
    /// Call [`WebHost::resize`] afterwards to relayout the current tree.
    pub fn apply_metrics(&mut self, metrics: MeasuredMetrics) {
        self.cell = metrics.cell();
        self.metrics = metrics;
    }

    /// Sets the viewport. The caller normally delivers a `context` event next.
    ///
    /// # Errors
    ///
    /// Returns an error for a non-finite or non-positive size.
    pub fn set_viewport(&mut self, viewport: Size) -> Result<(), WebError> {
        validate_viewport(viewport)?;
        self.context.viewport = viewport;
        Ok(())
    }

    /// Mounts an update without an app reference.
    ///
    /// The wasm wrapper uses this when the JavaScript host owns the app
    /// instance; focus and hover events are queued for [`WebHost::take_events`].
    ///
    /// # Errors
    ///
    /// Returns a validation or layout error.
    pub fn mount_update(&mut self, update: Update) -> Result<(), WebError> {
        self.apply_inner(update, true)
    }

    /// Applies an update without an app reference.
    ///
    /// # Errors
    ///
    /// Returns a validation or layout error.
    pub fn apply_update(&mut self, update: Update) -> Result<(), WebError> {
        self.apply_inner(update, false)
    }

    /// Drains queued focus and hover events.
    #[must_use]
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Resizes the viewport and recomputes geometry without an app reference.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid viewport or a layout failure.
    pub fn resize(&mut self, viewport: Size) -> Result<(), WebError> {
        validate_viewport(viewport)?;
        self.context.viewport = viewport;
        let Some(tree) = self.tree.as_ref() else {
            return Ok(());
        };
        let layout = compute_validated(LayoutRequest {
            tree,
            viewport,
            metrics: &self.metrics,
        })
        .map_err(WebError::Layout)?;
        let snapped = snap_pixels(&layout, 1.0).map_err(WebError::Layout)?;
        let changes = scroll::reconcile(tree, &snapped, &mut self.scroll);
        self.layout = Some(layout);
        self.snapped = Some(snapped);
        self.rebuild_scroll_trace(&changes, false);
        self.queue_hover();
        // A resize changes the frame without an app update, so it must advance
        // the revision: the browser mirror deduplicates frames by revision and
        // would otherwise drop every relayout.
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Starts an app and executes its first update and effects.
    ///
    /// # Errors
    ///
    /// Returns a validation, layout or call-loop error.
    pub fn mount_with<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        broker: &B,
    ) -> Result<(), WebError> {
        let previous = self.capture_effects;
        self.capture_effects = true;
        let result = self.mount(app);
        if let Err(error) = result {
            self.capture_effects = previous;
            self.effect_queue.clear();
            return Err(error);
        }
        let result = self.deliver_effects(app, broker);
        self.capture_effects = previous;
        self.effect_queue.clear();
        result
    }

    /// Starts an app without executing effects.
    ///
    /// # Errors
    ///
    /// Returns a validation or layout error.
    pub fn mount<A: App>(&mut self, app: &mut A) -> Result<(), WebError> {
        let context = self.context.clone();
        let update = app.start_update(&context);
        self.apply_inner(update, true)?;
        self.deliver_pending(app)
    }

    /// Applies one event and executes its `call` effects.
    ///
    /// # Errors
    ///
    /// Returns a validation, layout or call-loop error.
    pub fn dispatch_with<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        event: Event,
        broker: &B,
    ) -> Result<(), WebError> {
        let previous = self.capture_effects;
        self.capture_effects = true;
        let result = self.dispatch(app, event);
        if let Err(error) = result {
            self.capture_effects = previous;
            self.effect_queue.clear();
            return Err(error);
        }
        let result = self.deliver_effects(app, broker);
        self.capture_effects = previous;
        self.effect_queue.clear();
        result
    }

    /// Applies one event without executing effects.
    ///
    /// # Errors
    ///
    /// Returns a validation or layout error.
    pub fn dispatch<A: App>(&mut self, app: &mut A, event: Event) -> Result<(), WebError> {
        let context = self.context.clone();
        let update = app.update_to_tree(event, &context);
        self.apply(update)?;
        self.deliver_pending(app)
    }

    /// Routes one chord and executes the resulting events and calls.
    ///
    /// # Errors
    ///
    /// Returns a validation, layout or call-loop error.
    pub fn dispatch_key_with<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        chord: KeyChord,
        broker: &B,
    ) -> Result<(), WebError> {
        for event in self.key(chord) {
            self.dispatch_with(app, event, broker)?;
        }
        Ok(())
    }

    /// Applies one update.
    ///
    /// # Errors
    ///
    /// Returns a validation or layout error.
    pub fn apply(&mut self, update: Update) -> Result<(), WebError> {
        self.apply_inner(update, false)
    }

    /// Routes one chord through focus, editing, scrolling and activation.
    #[must_use]
    pub fn key(&mut self, chord: KeyChord) -> Vec<Event> {
        if self.tree.is_none() {
            return Vec::new();
        }
        if is_plain(chord, KeyCode::Tab) {
            return self.move_focus(true);
        }
        if is_shift_only(chord, KeyCode::Tab) {
            return self.move_focus(false);
        }
        let Some(focused) = self.focus else {
            return vec![Event::key(None, chord)];
        };
        let Some((kind, disabled)) = self.tree.as_ref().and_then(|tree| {
            let node = tree.node(focused)?;
            let disabled = focus::disabled_flags(tree);
            Some((node.kind, disabled[focused.index()]))
        }) else {
            return vec![Event::key(None, chord)];
        };
        if disabled {
            return Vec::new();
        }

        if kind == Kind::TextBox
            && chord.modifiers.ctrl
            && !chord.modifiers.alt
            && !chord.modifiers.meta
        {
            match chord.code {
                KeyCode::Char('a') => {
                    self.select_all();
                    self.rebuild_scroll_trace(&[], false);
                    return Vec::new();
                }
                KeyCode::Char('c') => {
                    // The selection reaches the embedder through the frame; the
                    // clipboard write is embedder policy.
                    self.rebuild_scroll_trace(&[], false);
                    return Vec::new();
                }
                _ => {}
            }
        }

        if kind == Kind::TextBox
            && !chord.modifiers.ctrl
            && !chord.modifiers.alt
            && !chord.modifiers.meta
        {
            match self.edit_key(chord) {
                EditKey::Ignored => {}
                EditKey::Consumed => {
                    self.rebuild_scroll_trace(&[], false);
                    return Vec::new();
                }
                EditKey::Change(text) => {
                    let Some(tree) = self.tree.as_ref() else {
                        return Vec::new();
                    };
                    return vec![
                        targeted(tree, EventKind::Change, focused)
                            .with_payload(EventPayload::Text(text)),
                    ];
                }
                EditKey::Submit(text) => {
                    let Some(tree) = self.tree.as_ref() else {
                        return Vec::new();
                    };
                    return vec![
                        targeted(tree, EventKind::Submit, focused)
                            .with_payload(EventPayload::Text(text)),
                    ];
                }
            }
        }

        if kind != Kind::TextBox
            && chord.modifiers.is_empty()
            && matches!(
                chord.code,
                KeyCode::PageUp | KeyCode::PageDown | KeyCode::Home | KeyCode::End
            )
            && self.scroll_by(chord.code)
        {
            return Vec::new();
        }

        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };
        let Some(node) = tree.node(focused) else {
            return vec![Event::key(None, chord)];
        };
        if is_plain(chord, KeyCode::Enter) && actionable(node) {
            return vec![targeted(tree, EventKind::Activate, focused)];
        }
        if is_plain(chord, KeyCode::Space)
            && (matches!(node.kind, Kind::Button) || matches!(node.role, Role::Tab))
            && actionable(node)
        {
            return vec![targeted(tree, EventKind::Activate, focused)];
        }
        vec![Event::key(Some(focused), chord)]
    }

    /// Starts an IME composition on the focused textbox.
    ///
    /// The host snapshots the text and the caret so later updates can replace
    /// the in-progress composition instead of appending to it.
    pub fn composition_start(&mut self) -> Vec<Event> {
        let Some(focused) = self.focus else {
            return Vec::new();
        };
        let deleted = if let Some(edit) = self.edit.as_mut() {
            let deleted = edit.delete_selection();
            edit.selection_anchor = edit.caret;
            edit.composition = Some(Composition {
                text: edit.text.clone(),
                caret: edit.caret,
            });
            deleted
        } else {
            false
        };
        if !deleted {
            return Vec::new();
        }
        let text = self.edit.as_ref().map(|edit| edit.text.clone());
        text.map_or_else(Vec::new, |text| self.change_event(focused, text))
    }

    /// Replaces the composition with its current `text`.
    ///
    /// Returns the `change` event the app must see.
    pub fn composition_update(&mut self, text: &str) -> Vec<Event> {
        self.composition_apply(text)
    }

    /// Commits the composition with its final `text`.
    pub fn composition_end(&mut self, text: &str) -> Vec<Event> {
        let events = self.composition_apply(text);
        if let Some(edit) = self.edit.as_mut() {
            edit.composition = None;
        }
        events
    }

    /// Inserts pasted text at the caret, replacing the selection.
    ///
    /// Line breaks become spaces, the payload is capped at the paste limit, and
    /// the app receives a single `change` event.
    #[must_use]
    pub fn paste(&mut self, text: &str) -> Vec<Event> {
        let Some(focused) = self.focus else {
            return Vec::new();
        };
        let is_textbox = self
            .tree
            .as_ref()
            .and_then(|tree| tree.node(focused))
            .is_some_and(|node| node.kind == Kind::TextBox);
        if !is_textbox {
            return Vec::new();
        }
        let inserted = taracea_host_core::paste::sanitize(text);
        if inserted.is_empty() {
            return Vec::new();
        }
        let Some(edit) = self.edit.as_mut() else {
            return Vec::new();
        };
        edit.delete_selection();
        edit.text.insert_str(edit.caret, &inserted);
        edit.caret += inserted.len();
        edit.selection_anchor = edit.caret;
        let value = edit.text.clone();
        self.change_event(focused, value)
    }

    /// Deletes the selection and returns the `change` event.
    pub fn cut(&mut self) -> Vec<Event> {
        let Some(focused) = self.focus else {
            return Vec::new();
        };
        let Some(edit) = self.edit.as_mut() else {
            return Vec::new();
        };
        if !edit.delete_selection() {
            return Vec::new();
        }
        let value = edit.text.clone();
        self.change_event(focused, value)
    }

    fn composition_apply(&mut self, text: &str) -> Vec<Event> {
        let Some(focused) = self.focus else {
            return Vec::new();
        };
        let Some(edit) = self.edit.as_mut() else {
            return Vec::new();
        };
        let base = edit.composition.clone().unwrap_or_else(|| Composition {
            text: edit.text.clone(),
            caret: edit.caret,
        });
        let caret = base.caret.min(base.text.len());
        let before = edit.text.clone();
        let mut next = base.text.clone();
        next.insert_str(caret, text);
        edit.composition = Some(base);
        edit.caret = caret + text.len();
        edit.selection_anchor = edit.caret;
        edit.text = next.clone();
        if next == before {
            return Vec::new();
        }
        self.change_event(focused, next)
    }

    fn change_event(&self, focused: NodeId, text: String) -> Vec<Event> {
        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };
        vec![targeted(tree, EventKind::Change, focused).with_payload(EventPayload::Text(text))]
    }

    /// Routes a pointer move and returns enter or leave events.
    ///
    /// Moves that stay inside the same node are coalesced so a high-rate mouse
    /// cannot force a full app update per pixel.
    pub fn pointer(&mut self, x: f32, y: f32) -> Vec<Event> {
        self.pointer = Some((x, y));
        let target = self.hit_test(x, y);
        let old = self.hover;
        if old == target {
            return Vec::new();
        }
        let mut events = Vec::with_capacity(2);
        if let Some(node) = old {
            events.push(Event::pointer(
                node,
                PointerEvent {
                    transition: PointerTransition::Leave,
                    x,
                    y,
                },
            ));
        }
        if let Some(node) = target {
            events.push(Event::pointer(
                node,
                PointerEvent {
                    transition: PointerTransition::Enter,
                    x,
                    y,
                },
            ));
        }
        self.hover = target;
        events
    }

    /// Focuses and activates the node under a primary click.
    pub fn click(&mut self, x: f32, y: f32) -> Vec<Event> {
        self.pointer = Some((x, y));
        let Some(target) = self.hit_test(x, y) else {
            return Vec::new();
        };
        let (focus_target, activation) = {
            let Some(tree) = self.tree.as_ref() else {
                return Vec::new();
            };
            let disabled = focus::disabled_flags(tree);
            let focus_target = focus_target(tree, target, &disabled);
            let is_textbox = tree
                .node(target)
                .is_some_and(|node| node.kind == Kind::TextBox);
            let activation = if is_textbox {
                None
            } else {
                activation_target(tree, target, &disabled)
                    .map(|id| targeted(tree, EventKind::Activate, id))
            };
            (focus_target, activation)
        };
        let mut events = Vec::new();
        if let Some(focus) = focus_target {
            events.extend(self.set_focus(Some(focus)));
        }
        if let Some(activation) = activation {
            events.push(activation);
        }
        events
    }

    /// Scrolls the nearest scroll container under the pointer.
    pub fn wheel(&mut self, x: f32, y: f32, lines: i32) -> Vec<Event> {
        self.wheel_at(
            x,
            y,
            0,
            lines.saturating_mul(WHEEL_ROWS.saturating_mul(self.cell.height as i32)),
        )
    }

    /// Scrolls the nearest scroll container horizontally.
    ///
    /// `columns` is positive to reveal content further right.
    pub fn wheel_h(&mut self, x: f32, y: f32, columns: i32) -> Vec<Event> {
        self.wheel_at(
            x,
            y,
            columns.saturating_mul(WHEEL_COLS.saturating_mul(self.cell.width as i32)),
            0,
        )
    }

    fn wheel_at(&mut self, x: f32, y: f32, dx: i32, dy: i32) -> Vec<Event> {
        self.pointer = Some((x, y));
        let Some(target) = self.hit_test(x, y) else {
            return Vec::new();
        };
        let (Some(tree), Some(snapped)) = (self.tree.as_ref(), self.snapped.as_ref()) else {
            return Vec::new();
        };
        let parents = focus::parents(tree);
        let container = if tree.node(target).is_some_and(scroll::is_scroll) {
            Some(target)
        } else {
            scroll::nearest(tree, &parents, target)
        };
        let Some(container) = container else {
            return Vec::new();
        };
        let Some((container, next_x, next_y)) =
            scroll::scroll_by(tree, snapped, &mut self.scroll, container, dx, dy)
        else {
            return Vec::new();
        };
        self.rebuild_scroll_trace(&[(container, next_x, next_y)], false);
        self.hover_events(x, y)
    }

    /// The serializable frame a browser mirrors into DOM.
    #[must_use]
    pub fn state(&self) -> State {
        let viewport = SizeState {
            width: self.context.viewport.width,
            height: self.context.viewport.height,
        };
        let mut state = State {
            viewport,
            theme: self.context.theme.as_str().to_owned(),
            color: self.context.color.as_str().to_owned(),
            palette: self.palette.state(),
            revision: self.revision,
            focus: self.focus.map(|id| id.0),
            hover: self.hover.map(|id| id.0),
            caret: None,
            selection: None,
            nodes: Vec::new(),
        };
        let Some(tree) = self.tree.as_ref() else {
            return state;
        };
        let Some(snapped) = self.snapped.as_ref() else {
            return state;
        };
        let width = self.context.viewport.width.max(1.0) as usize;
        let height = self.context.viewport.height.max(1.0) as usize;
        let view = scroll::ScrollView::build(tree, snapped, &self.scroll, width, height);
        let disabled = focus::disabled_flags(tree);
        let parents = focus::parents(tree);
        state.nodes = tree
            .nodes
            .iter()
            .map(|node| {
                let rect = snapped
                    .rects
                    .get(node.id.index())
                    .copied()
                    .unwrap_or_default();
                let offset = view.offset(node.id);
                let offset_x = view.offset_x(node.id);
                let text = node_text(node);
                let lines = snapped
                    .text
                    .iter()
                    .find(|block| block.node == node.id)
                    .map(|block| {
                        let full = text.as_deref().unwrap_or("");
                        block
                            .lines
                            .iter()
                            .filter_map(|line| {
                                let slice =
                                    full.get(line.byte_start as usize..line.byte_end as usize)?;
                                Some(LineState {
                                    x: line.rect.x - offset_x,
                                    y: line.rect.y - offset,
                                    width: line.rect.width,
                                    height: line.rect.height,
                                    text: slice.to_owned(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                NodeState {
                    id: node.id.0,
                    parent: parents[node.id.index()].map(|(parent, _)| parent.0),
                    kind: node.kind.as_str(),
                    role: node.role.as_str(),
                    rect: RectState {
                        x: rect.x - offset_x,
                        y: rect.y - offset,
                        width: rect.width,
                        height: rect.height,
                    },
                    label: node.props.label.clone(),
                    text,
                    action: node.props.action,
                    key: node.key,
                    focusable: node.props.focusable,
                    disabled: disabled[node.id.index()],
                    selected: node.state.selected,
                    checked: node.state.checked,
                    expanded: node.state.expanded,
                    clips: node.props.overflow != Overflow::Visible,
                    style: style_for(node, disabled[node.id.index()], self.palette),
                    lines,
                }
            })
            .collect();
        state.caret = self.caret_state(&view);
        state.selection = self.selection_state(&view);
        state
    }

    fn caret_state(&self, view: &scroll::ScrollView) -> Option<CaretState> {
        let focus = self.focus?;
        let edit = self.edit.as_ref()?;
        let tree = self.tree.as_ref()?;
        let snapped = self.snapped.as_ref()?;
        let offset = view.offset(focus);
        let offset_x = view.offset_x(focus);
        let block = snapped.text.iter().find(|block| block.node == focus)?;
        let line = block.lines.first()?;
        let caret = edit.caret.min(edit.text.len());
        if !edit.text.is_char_boundary(caret) {
            return None;
        }
        let advance: f32 = edit.text[..caret]
            .chars()
            .map(|ch| self.metrics.advance(ch))
            .sum();
        let rect = snapped.rects.get(focus.index())?;
        let _ = tree.node(focus)?;
        Some(CaretState {
            node: focus.0,
            x: line.rect.x - offset_x + advance.round() as i32,
            y: line.rect.y - offset,
            height: if line.rect.height > 0 {
                line.rect.height
            } else {
                rect.height
            },
        })
    }

    fn selection_state(&self, view: &scroll::ScrollView) -> Option<SelectionState> {
        let focus = self.focus?;
        let edit = self.edit.as_ref()?;
        let (start, end) = edit.selection()?;
        let snapped = self.snapped.as_ref()?;
        let offset = view.offset(focus);
        let offset_x = view.offset_x(focus);
        let block = snapped.text.iter().find(|block| block.node == focus)?;
        let line = block.lines.first()?;
        let start = clamp_caret(&edit.text, start);
        let end = clamp_caret(&edit.text, end);
        let x0 = line.rect.x - offset_x + self.advance(&edit.text[..start]);
        let x1 = line.rect.x - offset_x + self.advance(&edit.text[..end]);
        Some(SelectionState {
            node: focus.0,
            start: start as u32,
            end: end as u32,
            text: edit.text[start..end].to_owned(),
            rects: vec![RectState {
                x: x0,
                y: line.rect.y - offset,
                width: (x1 - x0).max(1),
                height: line.rect.height,
            }],
        })
    }

    fn advance(&self, text: &str) -> i32 {
        text.chars()
            .map(|ch| self.metrics.advance(ch))
            .sum::<f32>()
            .round() as i32
    }

    fn select_all(&mut self) {
        if let Some(edit) = self.edit.as_mut() {
            edit.selection_anchor = 0;
            edit.caret = edit.text.len();
        }
    }

    fn edit_key(&mut self, chord: KeyChord) -> EditKey {
        let Some(edit) = self.edit.as_mut() else {
            return EditKey::Ignored;
        };
        let extend = chord.modifiers.shift;
        match chord.code {
            KeyCode::Char(ch) if !ch.is_control() => {
                edit.delete_selection();
                edit.text.insert(edit.caret, ch);
                edit.caret += ch.len_utf8();
                edit.selection_anchor = edit.caret;
                EditKey::Change(edit.text.clone())
            }
            KeyCode::Space => {
                edit.delete_selection();
                edit.text.insert(edit.caret, ' ');
                edit.caret += 1;
                edit.selection_anchor = edit.caret;
                EditKey::Change(edit.text.clone())
            }
            KeyCode::Backspace => {
                if !edit.delete_selection() {
                    if edit.caret == 0 {
                        return EditKey::Consumed;
                    }
                    let previous = previous_boundary(&edit.text, edit.caret);
                    edit.text.replace_range(previous..edit.caret, "");
                    edit.caret = previous;
                }
                edit.selection_anchor = edit.caret;
                EditKey::Change(edit.text.clone())
            }
            KeyCode::Delete => {
                if !edit.delete_selection() {
                    if edit.caret >= edit.text.len() {
                        return EditKey::Consumed;
                    }
                    let next = next_boundary(&edit.text, edit.caret);
                    edit.text.replace_range(edit.caret..next, "");
                }
                edit.selection_anchor = edit.caret;
                EditKey::Change(edit.text.clone())
            }
            KeyCode::Left => {
                let to = previous_boundary(&edit.text, edit.caret);
                move_caret(edit, to, extend);
                EditKey::Consumed
            }
            KeyCode::Right => {
                let to = next_boundary(&edit.text, edit.caret);
                move_caret(edit, to, extend);
                EditKey::Consumed
            }
            KeyCode::Home => {
                move_caret(edit, 0, extend);
                EditKey::Consumed
            }
            KeyCode::End => {
                move_caret(edit, edit.text.len(), extend);
                EditKey::Consumed
            }
            KeyCode::Escape => {
                edit.selection_anchor = edit.caret;
                EditKey::Consumed
            }
            KeyCode::Enter => EditKey::Submit(edit.text.clone()),
            _ => EditKey::Ignored,
        }
    }

    fn apply_inner(&mut self, update: Update, initial: bool) -> Result<(), WebError> {
        update.tree.validate().map_err(WebError::Tree)?;
        update.effects.validate().map_err(WebError::Effects)?;

        let (old_focus, old_index, old_anchor) = match self.tree.as_ref() {
            Some(tree) => {
                let order = focus::order(tree);
                let index = self
                    .focus
                    .and_then(|focused| order.iter().position(|node| *node == focused));
                let parents = focus::parents(tree);
                let anchor = self.focus.and_then(|id| focus::anchor(tree, &parents, id));
                (self.focus, index, anchor)
            }
            None => (self.focus, None, None),
        };

        let disabled = focus::disabled_flags(&update.tree);
        let order = focus::order(&update.tree);
        let mut next_focus = old_anchor
            .as_ref()
            .and_then(|anchor| focus::resolve(&update.tree, anchor))
            .filter(|id| focus::is_focusable(&update.tree, *id, &disabled));
        if next_focus.is_none() {
            if old_focus.is_some() {
                if !order.is_empty() {
                    let index = old_index.unwrap_or(0).min(order.len() - 1);
                    next_focus = Some(order[index]);
                }
            } else if initial {
                next_focus = order.iter().copied().find(|id| {
                    update
                        .tree
                        .node(*id)
                        .is_some_and(|node| node.props.autofocus)
                });
            }
        }
        for effect in &update.effects {
            if let Effect::Focus(id) = effect
                && focus::is_focusable(&update.tree, *id, &disabled)
            {
                next_focus = Some(*id);
            }
        }

        // Ignored pointer and key events must not relayout or produce a new
        // browser frame. This is what keeps hover and stray keys cheap.
        if self.tree.as_ref() == Some(&update.tree)
            && self
                .layout
                .as_ref()
                .is_some_and(|layout| layout.viewport == self.context.viewport)
            && self.snapped.is_some()
            && self.focus == next_focus
            && update.effects.is_empty()
        {
            self.effects = update.effects;
            return Ok(());
        }

        let layout = compute_validated(LayoutRequest {
            tree: &update.tree,
            viewport: self.context.viewport,
            metrics: &self.metrics,
        })
        .map_err(WebError::Layout)?;
        let snapped = snap_pixels(&layout, 1.0).map_err(WebError::Layout)?;

        let mut changes = scroll::reconcile(&update.tree, &snapped, &mut self.scroll);
        if let Some(focus) = next_focus {
            record_change(
                &mut changes,
                scroll::reveal(
                    &update.tree,
                    &snapped,
                    &mut self.scroll,
                    focus,
                    ScrollAlign::Nearest,
                ),
            );
        }

        let mut trace = std::mem::take(&mut self.scratch);
        trace.clear();
        match self.tree.as_ref() {
            Some(previous) => diff(previous, &update.tree, &mut trace),
            None => create_all(&update.tree, &mut trace),
        }
        push_geometry(&update.tree, &layout, &mut trace);
        if old_focus != next_focus {
            trace.push(Command::Focus {
                node: next_focus.map(|id| id.0),
            });
        }
        for (id, x, y) in &changes {
            trace.push(Command::Scroll {
                node: id.0,
                x: *x as f32,
                y: *y as f32,
            });
        }
        push_theme(
            self.context.theme,
            self.context.color,
            &mut self.resolved_theme,
            &mut trace,
        );
        trace.push(Command::Paint);

        self.edit = edit_for(&update.tree, next_focus, self.edit.as_ref());
        self.tree = Some(update.tree);
        self.layout = Some(layout);
        self.snapped = Some(snapped);
        self.focus = next_focus;
        self.queue_effects(&update.effects);
        self.effects = update.effects;
        self.scratch = std::mem::replace(&mut self.trace, trace);
        self.queue_hover();
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    fn move_focus(&mut self, forward: bool) -> Vec<Event> {
        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };
        let order = focus::order(tree);
        if order.is_empty() {
            return self.set_focus(None);
        }
        let current = self
            .focus
            .and_then(|focused| order.iter().position(|node| *node == focused));
        let next = match current {
            Some(index) if forward => order[(index + 1) % order.len()],
            Some(index) => order[(index + order.len() - 1) % order.len()],
            None if forward => order[0],
            None => order[order.len() - 1],
        };
        if self.focus == Some(next) {
            return Vec::new();
        }
        self.set_focus(Some(next))
    }

    fn set_focus(&mut self, next: Option<NodeId>) -> Vec<Event> {
        let old = self.focus;
        if old == next {
            return Vec::new();
        }
        let mut events = Vec::with_capacity(2);
        if let Some(tree) = self.tree.as_ref() {
            if let Some(old) = old {
                events.push(targeted(tree, EventKind::Blur, old));
            }
            if let Some(next) = next {
                events.push(targeted(tree, EventKind::Focus, next));
            }
        }
        self.focus = next;
        self.edit = self
            .tree
            .as_ref()
            .and_then(|tree| edit_for(tree, next, self.edit.as_ref()));
        let change = self.reveal_focused();
        let changes: Vec<_> = change.into_iter().collect();
        self.rebuild_scroll_trace(&changes, old != next);
        self.queue_hover();
        events
    }

    fn scroll_by(&mut self, code: KeyCode) -> bool {
        let Some(focus) = self.focus else {
            return false;
        };
        let (Some(tree), Some(snapped)) = (self.tree.as_ref(), self.snapped.as_ref()) else {
            return false;
        };
        let parents = focus::parents(tree);
        let container = if tree.node(focus).is_some_and(scroll::is_scroll) {
            Some(focus)
        } else {
            scroll::nearest(tree, &parents, focus)
        };
        let Some(container) = container else {
            return false;
        };
        let max = scroll::max_offset(tree, snapped, container);
        let current = scroll::window_y(tree, &self.scroll, container).unwrap_or(0);
        let rect = snapped
            .rects
            .get(container.index())
            .copied()
            .unwrap_or_default();
        let page = (rect.height - self.cell.height as i32).max(self.cell.height as i32);
        let target = match code {
            KeyCode::PageUp => (current - page).max(0),
            KeyCode::PageDown => (current + page).min(max),
            KeyCode::Home => 0,
            KeyCode::End => max,
            _ => return false,
        };
        if target == current {
            return true;
        }
        let Some(index) = self
            .scroll
            .iter()
            .position(|window| focus::resolve(tree, &window.anchor) == Some(container))
        else {
            return true;
        };
        self.scroll[index].y = target;
        let x = self.scroll[index].x;
        self.rebuild_scroll_trace(&[(container, x, target)], false);
        self.queue_hover();
        true
    }

    fn reveal_focused(&mut self) -> Option<(NodeId, i32, i32)> {
        let focus = self.focus?;
        let tree = self.tree.as_ref()?;
        let snapped = self.snapped.as_ref()?;
        scroll::reveal(tree, snapped, &mut self.scroll, focus, ScrollAlign::Nearest)
    }

    fn rebuild_scroll_trace(&mut self, changes: &[(NodeId, i32, i32)], focus_changed: bool) {
        let (Some(tree), Some(layout)) = (self.tree.as_ref(), self.layout.as_ref()) else {
            return;
        };
        let mut trace = std::mem::take(&mut self.scratch);
        trace.clear();
        push_geometry(tree, layout, &mut trace);
        if focus_changed {
            trace.push(Command::Focus {
                node: self.focus.map(|id| id.0),
            });
        }
        for (id, x, y) in changes {
            trace.push(Command::Scroll {
                node: id.0,
                x: *x as f32,
                y: *y as f32,
            });
        }
        push_theme(
            self.context.theme,
            self.context.color,
            &mut self.resolved_theme,
            &mut trace,
        );
        trace.push(Command::Paint);
        self.scratch = std::mem::replace(&mut self.trace, trace);
        self.revision = self.revision.wrapping_add(1);
    }

    fn hit_test(&self, x: f32, y: f32) -> Option<NodeId> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let tree = self.tree.as_ref()?;
        let snapped = self.snapped.as_ref()?;
        let width = self.context.viewport.width.max(1.0) as usize;
        let height = self.context.viewport.height.max(1.0) as usize;
        if x >= width as f32 || y >= height as f32 {
            return None;
        }
        let view = scroll::ScrollView::build(tree, snapped, &self.scroll, width, height);
        for node in tree.nodes.iter().rev() {
            let Some(rect) = snapped.rects.get(node.id.index()) else {
                continue;
            };
            let offset = view.offset(node.id);
            let offset_x = view.offset_x(node.id);
            let x0 = (rect.x - offset_x) as f32;
            let y0 = (rect.y - offset) as f32;
            if x < x0 || x >= x0 + rect.width as f32 || y < y0 || y >= y0 + rect.height as f32 {
                continue;
            }
            if let Some(clip) = view.clip(node.id)
                && (x < clip.x0 as f32
                    || x >= clip.x1 as f32
                    || y < clip.y0 as f32
                    || y >= clip.y1 as f32)
            {
                continue;
            }
            return Some(node.id);
        }
        None
    }

    fn hover_events(&mut self, x: f32, y: f32) -> Vec<Event> {
        let target = self.hit_test(x, y);
        if target == self.hover {
            return Vec::new();
        }
        let old = self.hover;
        self.hover = target;
        let mut events = Vec::with_capacity(2);
        if let Some(node) = old {
            events.push(Event::pointer(
                node,
                PointerEvent {
                    transition: PointerTransition::Leave,
                    x,
                    y,
                },
            ));
        }
        if let Some(node) = target {
            events.push(Event::pointer(
                node,
                PointerEvent {
                    transition: PointerTransition::Enter,
                    x,
                    y,
                },
            ));
        }
        events
    }

    fn queue_hover(&mut self) {
        if let Some((x, y)) = self.pointer {
            let events = self.hover_events(x, y);
            self.events.extend(events);
        }
    }

    fn queue_effects(&mut self, effects: &Effects) {
        if self.capture_effects {
            self.effect_queue.extend(effects.as_slice().iter().cloned());
        }
    }

    fn deliver_pending<A: App>(&mut self, app: &mut A) -> Result<(), WebError> {
        for _ in 0..8 {
            let events = std::mem::take(&mut self.events);
            if events.is_empty() {
                return Ok(());
            }
            for event in events {
                let context = self.context.clone();
                let update = app.update_to_tree(event, &context);
                self.apply(update)?;
            }
        }
        Ok(())
    }

    fn deliver_effects<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        broker: &B,
    ) -> Result<(), WebError> {
        for _ in 0..32 {
            let effects = std::mem::take(&mut self.effect_queue);
            let calls: Vec<CallRequest> = effects
                .iter()
                .filter_map(|effect| match effect {
                    Effect::Call(request) => Some(request.clone()),
                    _ => None,
                })
                .collect();
            if calls.is_empty() {
                return Ok(());
            }
            for request in calls {
                let outcome = broker.call(&request);
                let event = Event::result(request.request, outcome);
                let context = self.context.clone();
                let update = app.update_to_tree(event, &context);
                self.apply(update)?;
                self.deliver_pending(app)?;
            }
        }
        Err(WebError::EffectLoop)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum EditKey {
    Ignored,
    Consumed,
    Change(String),
    Submit(String),
}

fn is_plain(chord: KeyChord, code: KeyCode) -> bool {
    chord.code == code && chord.modifiers.is_empty()
}

fn is_shift_only(chord: KeyChord, code: KeyCode) -> bool {
    chord.code == code
        && chord.modifiers.shift
        && !chord.modifiers.ctrl
        && !chord.modifiers.alt
        && !chord.modifiers.meta
}

fn actionable(node: &Node) -> bool {
    node.props.action.is_some()
        || matches!(node.kind, Kind::Button | Kind::TextBox)
        || matches!(node.role, Role::Tab)
}

fn targeted(tree: &Tree, kind: EventKind, id: NodeId) -> Event {
    let mut event = Event::new(kind).with_node(id);
    if let Some(node) = tree.node(id) {
        if let Some(key) = node.key {
            event = event.with_key(key);
        }
        if let Some(action) = node.props.action {
            event = event.with_action(action);
        }
    }
    event
}

fn focus_target(tree: &Tree, target: NodeId, disabled: &[bool]) -> Option<NodeId> {
    let parents = focus::parents(tree);
    let mut current = Some(target);
    while let Some(id) = current {
        if focus::is_focusable(tree, id, disabled) {
            return Some(id);
        }
        current = parents[id.index()].map(|(parent, _)| parent);
    }
    None
}

fn activation_target(tree: &Tree, target: NodeId, disabled: &[bool]) -> Option<NodeId> {
    let parents = focus::parents(tree);
    let mut current = Some(target);
    while let Some(id) = current {
        let node = tree.node(id)?;
        if !disabled[id.index()] && node.props.action.is_some() {
            return Some(id);
        }
        current = parents[id.index()].map(|(parent, _)| parent);
    }
    None
}

fn edit_for(tree: &Tree, focus: Option<NodeId>, previous: Option<&EditState>) -> Option<EditState> {
    let id = focus?;
    let node = tree.node(id)?;
    if node.kind != Kind::TextBox {
        return None;
    }
    let value = node.props.value.clone().unwrap_or_default();
    let parents = focus::parents(tree);
    let anchor = focus::anchor(tree, &parents, id)?;
    if let Some(previous) = previous
        && previous.anchor == anchor
    {
        if previous.text == value {
            return Some(previous.clone());
        }
        return Some(EditState {
            anchor,
            caret: clamp_caret(&value, previous.caret),
            selection_anchor: clamp_caret(&value, previous.selection_anchor),
            text: value,
            composition: previous.composition.clone(),
        });
    }
    Some(EditState {
        anchor,
        caret: value.len(),
        selection_anchor: value.len(),
        text: value,
        composition: None,
    })
}

fn move_caret(edit: &mut EditState, to: usize, extend: bool) {
    edit.caret = to;
    if !extend {
        edit.selection_anchor = to;
    }
}

fn clamp_caret(text: &str, caret: usize) -> usize {
    let mut caret = caret.min(text.len());
    while !text.is_char_boundary(caret) {
        caret -= 1;
    }
    caret
}

fn previous_boundary(text: &str, caret: usize) -> usize {
    let mut index = caret.min(text.len());
    if index == 0 {
        return 0;
    }
    index -= 1;
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn next_boundary(text: &str, caret: usize) -> usize {
    let len = text.len();
    let mut index = caret.min(len);
    if index >= len {
        return len;
    }
    index += 1;
    while index < len && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn record_change(changes: &mut Vec<(NodeId, i32, i32)>, change: Option<(NodeId, i32, i32)>) {
    if let Some((id, x, y)) = change {
        changes.retain(|(node, _, _)| *node != id);
        changes.push((id, x, y));
    }
}

fn validate_viewport(viewport: Size) -> Result<(), WebError> {
    if !viewport.width.is_finite()
        || viewport.width <= 0.0
        || !viewport.height.is_finite()
        || viewport.height <= 0.0
    {
        return Err(WebError::Viewport {
            width: viewport.width,
            height: viewport.height,
        });
    }
    Ok(())
}

fn node_text(node: &Node) -> Option<String> {
    match node.kind {
        Kind::Text | Kind::Heading | Kind::Button => node.props.text.clone(),
        Kind::TextBox => node.props.value.clone(),
        _ => None,
    }
}

/// A resolved CSS palette for the browser.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Palette {
    tokens: [&'static str; 10],
}

impl Palette {
    const fn resolve(theme: Theme) -> Self {
        let tokens = if matches!(theme, Theme::Light) {
            LIGHT
        } else {
            DARK
        };
        Self { tokens }
    }

    const fn color(self, token: Token) -> &'static str {
        self.tokens[token.index()]
    }

    fn state(self) -> PaletteState {
        PaletteState {
            surface: self.color(Token::Surface).to_owned(),
            surface_raised: self.color(Token::SurfaceRaised).to_owned(),
            text: self.color(Token::Text).to_owned(),
            text_muted: self.color(Token::TextMuted).to_owned(),
            accent: self.color(Token::Accent).to_owned(),
            accent_text: self.color(Token::AccentText).to_owned(),
            danger: self.color(Token::Danger).to_owned(),
            focus: self.color(Token::Focus).to_owned(),
            selection: self.color(Token::Selection).to_owned(),
            disabled: self.color(Token::Disabled).to_owned(),
        }
    }
}

const LIGHT: [&str; 10] = [
    "#f6f7f9", "#ffffff", "#1c2128", "#5a6672", "#0b63ce", "#ffffff", "#b42318", "#0b63ce",
    "#cfe3ff", "#98a2ad",
];

const DARK: [&str; 10] = [
    "#0f1419", "#171d24", "#e6edf3", "#9aa7b3", "#4c9aff", "#08111a", "#ff7b72", "#4c9aff",
    "#1f3a5f", "#5c6773",
];

fn style_for(node: &Node, disabled: bool, palette: Palette) -> StyleState {
    if disabled {
        return StyleState {
            color: palette.color(Token::Disabled),
            background: None,
            bold: false,
        };
    }
    if node.state.selected == Some(true) {
        if matches!(node.role, Role::Tab) {
            return StyleState {
                color: palette.color(Token::AccentText),
                background: Some(palette.color(Token::Accent)),
                bold: true,
            };
        }
        return StyleState {
            color: palette.color(Token::Text),
            background: Some(palette.color(Token::Selection)),
            bold: false,
        };
    }
    match node.role {
        Role::Tab => StyleState {
            color: palette.color(Token::Text),
            background: None,
            bold: true,
        },
        Role::Status => StyleState {
            color: palette.color(Token::TextMuted),
            background: None,
            bold: false,
        },
        _ if matches!(node.kind, Kind::Heading) => StyleState {
            color: palette.color(Token::Text),
            background: None,
            bold: true,
        },
        _ if matches!(node.kind, Kind::Button | Kind::TextBox | Kind::Table) => StyleState {
            color: palette.color(Token::Text),
            background: Some(palette.color(Token::SurfaceRaised)),
            bold: false,
        },
        _ => StyleState {
            color: palette.color(Token::Text),
            background: None,
            bold: false,
        },
    }
}

/// The complete frame sent to the browser.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    /// Viewport in logical pixels.
    pub viewport: SizeState,
    /// Resolved theme name.
    pub theme: String,
    /// Resolved color profile name.
    pub color: String,
    /// Resolved semantic palette.
    pub palette: PaletteState,
    /// Monotonic committed-frame counter.
    pub revision: u64,
    /// Focused node, if any.
    pub focus: Option<u32>,
    /// Hovered node, if any.
    pub hover: Option<u32>,
    /// Caret position for the focused textbox, if any.
    pub caret: Option<CaretState>,
    /// Text selection in the focused textbox, if any.
    pub selection: Option<SelectionState>,
    /// Nodes in pre-order.
    pub nodes: Vec<NodeState>,
}

/// The selected range of the focused textbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SelectionState {
    /// Textbox node.
    pub node: u32,
    /// First selected byte offset.
    pub start: u32,
    /// End byte offset, exclusive.
    pub end: u32,
    /// Selected text, for the embedder's clipboard.
    pub text: String,
    /// Highlight rectangles in viewport coordinates.
    pub rects: Vec<RectState>,
}

/// A size in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SizeState {
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// The resolved CSS colors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaletteState {
    /// Page background.
    pub surface: String,
    /// Raised panel background.
    pub surface_raised: String,
    /// Primary text.
    pub text: String,
    /// Secondary text.
    pub text_muted: String,
    /// Selection and active tab.
    pub accent: String,
    /// Text on accent.
    pub accent_text: String,
    /// Errors and destructive actions.
    pub danger: String,
    /// Focus ring.
    pub focus: String,
    /// Text selection.
    pub selection: String,
    /// Disabled content.
    pub disabled: String,
}

/// One node in the DOM mirror.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NodeState {
    /// Frame-local id.
    pub id: u32,
    /// Parent id.
    pub parent: Option<u32>,
    /// Primitive kind.
    pub kind: &'static str,
    /// Accessibility role.
    pub role: &'static str,
    /// Absolute viewport rectangle after scroll.
    pub rect: RectState,
    /// Accessible label.
    pub label: Option<String>,
    /// Full text or textbox value.
    pub text: Option<String>,
    /// App-defined action.
    pub action: Option<u32>,
    /// Identity key.
    pub key: Option<u64>,
    /// Focusable flag.
    pub focusable: bool,
    /// Disabled state, inherited.
    pub disabled: bool,
    /// Selected state.
    pub selected: Option<bool>,
    /// Checked state.
    pub checked: Option<bool>,
    /// Expanded state.
    pub expanded: Option<bool>,
    /// The node clips its children.
    pub clips: bool,
    /// Resolved inline style.
    pub style: StyleState,
    /// Broken text lines in absolute viewport coordinates.
    pub lines: Vec<LineState>,
}

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RectState {
    /// Left.
    pub x: i32,
    /// Top.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// One broken text line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LineState {
    /// Left.
    pub x: i32,
    /// Top.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Text in the line.
    pub text: String,
}

/// Resolved text style for a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct StyleState {
    /// CSS color.
    pub color: &'static str,
    /// CSS background, when any.
    pub background: Option<&'static str>,
    /// Bold weight.
    pub bold: bool,
}

/// The caret rectangle for the focused textbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CaretState {
    /// Textbox node.
    pub node: u32,
    /// Absolute left.
    pub x: i32,
    /// Absolute top.
    pub y: i32,
    /// Height.
    pub height: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(width: f32, height: f32) -> Context {
        let mut context = Context::new(Platform::Web, Size::new(width, height));
        context.theme = Theme::Dark;
        context
    }

    struct Static {
        element: Element,
    }

    impl App for Static {
        fn init(_context: &Context) -> Self {
            Self {
                element: Element::new(Kind::Text).text("hello"),
            }
        }

        fn view(&self, _context: &Context) -> Element {
            self.element.clone()
        }

        fn update(&mut self, _event: Event, _context: &Context) -> Effects {
            Effects::none()
        }
    }

    fn buttons() -> Element {
        Element::new(Kind::Column)
            .child(Element::new(Kind::Button).key(1).text("One").action(10))
            .child(Element::new(Kind::TextBox).key(2).value("hello").action(20))
    }

    #[test]
    fn rejects_a_non_web_context() {
        let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
        assert_eq!(WebHost::new(context).unwrap_err(), WebError::NotWeb);
    }

    #[test]
    fn a_wide_row_scrolls_horizontally() {
        struct Wide;

        impl App for Wide {
            fn init(_context: &Context) -> Self {
                Self
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::Table).label("wide").child(
                        Element::new(Kind::Row).child(
                            Element::new(Kind::Text)
                                .role(Role::Cell)
                                .text("x".repeat(400)),
                        ),
                    ),
                )
            }

            fn update(&mut self, _event: Event, _context: &Context) -> Effects {
                Effects::none()
            }
        }

        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Wide;
        host.mount(&mut app).unwrap();
        let table = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.kind == Kind::Table)
            .unwrap()
            .id;
        let rect = host.state().nodes[table.index()].rect;
        let x = rect.x as f32 + rect.width as f32 / 2.0;
        let y = rect.y as f32 + rect.height as f32 / 2.0;

        let before = host.state().nodes[3].lines[0].x;
        let _ = host.wheel_h(x, y, 1);
        let after = host.state().nodes[3].lines[0].x;
        assert!(after < before, "line moved left: {before} -> {after}");
    }

    #[test]
    fn state_contains_nodes_and_geometry() {
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Static {
            element: Element::new(Kind::Column)
                .child(Element::new(Kind::Heading).text("Files"))
                .child(Element::new(Kind::Button).text("Refresh").action(1)),
        };
        host.mount(&mut app).unwrap();
        let state = host.state();
        assert_eq!(state.theme, "dark");
        assert_eq!(state.nodes.len(), 3);
        assert!(state.nodes.iter().any(|node| node.kind == "heading"));
        assert!(state.nodes.iter().any(|node| node.action == Some(1)));
        let root = &state.nodes[0];
        assert_eq!(root.rect.x, 0);
        assert_eq!(root.rect.y, 0);
    }

    #[test]
    fn measured_metrics_change_the_geometry_after_resize() {
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Static {
            element: Element::new(Kind::Column).child(Element::new(Kind::Text).text("WWW")),
        };
        host.mount(&mut app).unwrap();
        let before = host.state().nodes[1].lines[0].width;

        let mut metrics = MeasuredMetrics::monospace(CELL);
        metrics.set_advance('W', 20.0);
        host.apply_metrics(metrics);
        host.resize(Size::new(320.0, 200.0)).unwrap();

        let after = host.state().nodes[1].lines[0].width;
        assert!(after > before, "measured W is wider: {before} -> {after}");
    }

    #[test]
    fn a_resize_advances_the_revision_and_keeps_focus() {
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Static { element: buttons() };
        host.mount(&mut app).unwrap();
        let _ = host.key(KeyChord::new(KeyCode::Tab));
        let focus = host.focused();
        assert!(focus.is_some(), "tab focuses the first widget");
        let revision = host.revision();

        host.resize(Size::new(480.0, 240.0)).unwrap();

        assert!(
            host.revision() > revision,
            "the mirror must see the new geometry"
        );
        assert_eq!(host.focused(), focus);
        assert_eq!(host.state().viewport.width, 480.0);
    }

    #[test]
    fn paste_replaces_the_selection_and_cut_deletes_it() {
        struct Field {
            value: String,
        }
        impl App for Field {
            fn init(_context: &Context) -> Self {
                Self {
                    value: String::new(),
                }
            }
            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::TextBox)
                        .key(1)
                        .value(self.value.clone())
                        .action(4)
                        .autofocus(true),
                )
            }
            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if event.kind == EventKind::Change
                    && let EventPayload::Text(text) = event.payload
                {
                    self.value = text;
                }
                Effects::none()
            }
        }

        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Field {
            value: String::new(),
        };
        host.mount(&mut app).unwrap();
        let ctrl_a = KeyChord::new(KeyCode::Char('a')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        let _ = host.key(ctrl_a);

        for event in host.paste("a\nb") {
            host.dispatch(&mut app, event).unwrap();
        }
        assert_eq!(app.value, "a b");
        assert_eq!(host.state().selection, None);

        let _ = host.key(ctrl_a);
        for event in host.cut() {
            host.dispatch(&mut app, event).unwrap();
        }
        assert_eq!(app.value, "");
        assert!(host.cut().is_empty(), "nothing left to cut");
    }

    #[test]
    fn selection_reaches_the_frame_with_rects() {
        struct Field {
            value: String,
        }
        impl App for Field {
            fn init(_context: &Context) -> Self {
                Self {
                    value: "hello".to_owned(),
                }
            }
            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::TextBox)
                        .key(1)
                        .value(self.value.clone())
                        .action(4)
                        .autofocus(true),
                )
            }
            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if event.kind == EventKind::Change
                    && let EventPayload::Text(text) = event.payload
                {
                    self.value = text;
                }
                Effects::none()
            }
        }

        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Field {
            value: "hello".to_owned(),
        };
        host.mount(&mut app).unwrap();

        let _ = host.key(KeyChord::new(KeyCode::Home));
        let shift = Modifiers {
            shift: true,
            ..Modifiers::NONE
        };
        for _ in 0..2 {
            let _ = host.key(KeyChord::new(KeyCode::Right).with_modifiers(shift));
        }
        let state = host.state();
        let selection = state.selection.expect("a selection is present");
        assert_eq!(selection.text, "he");
        assert_eq!((selection.start, selection.end), (0, 2));
        assert!(!selection.rects.is_empty());
        assert!(selection.rects[0].width > 0);

        for event in host.key(KeyChord::new(KeyCode::Char('x'))) {
            host.dispatch(&mut app, event).unwrap();
        }
        assert_eq!(app.value, "xllo");
        assert!(host.state().selection.is_none());

        let ctrl_a = KeyChord::new(KeyCode::Char('a')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        assert!(host.key(ctrl_a).is_empty());
        assert_eq!(host.state().selection.unwrap().text, "xllo");
    }

    #[test]
    fn key_editing_commits_change_and_submit() {
        struct Field {
            value: String,
            submits: Vec<String>,
        }
        impl App for Field {
            fn init(_context: &Context) -> Self {
                Self {
                    value: "hello".to_owned(),
                    submits: Vec::new(),
                }
            }
            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::TextBox)
                        .key(1)
                        .value(self.value.clone())
                        .action(4)
                        .autofocus(true),
                )
            }
            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if let EventPayload::Text(text) = event.payload {
                    match event.kind {
                        EventKind::Change => self.value = text,
                        EventKind::Submit => self.submits.push(text),
                        _ => {}
                    }
                }
                Effects::none()
            }
        }
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Field::init(&context(320.0, 200.0));
        host.mount(&mut app).unwrap();
        host.dispatch_key_with(&mut app, KeyChord::new(KeyCode::Char('!')), &NoopBroker)
            .unwrap();
        assert_eq!(app.value, "hello!");
        host.dispatch_key_with(&mut app, KeyChord::new(KeyCode::Enter), &NoopBroker)
            .unwrap();
        assert_eq!(app.submits, vec!["hello!".to_owned()]);
    }

    #[test]
    fn composition_replaces_the_preview_and_keeps_the_caret() {
        struct Field {
            value: String,
        }
        impl App for Field {
            fn init(_context: &Context) -> Self {
                Self {
                    value: String::new(),
                }
            }
            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::TextBox)
                        .key(1)
                        .value(self.value.clone())
                        .action(4)
                        .autofocus(true),
                )
            }
            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if event.kind == EventKind::Change
                    && let EventPayload::Text(text) = event.payload
                {
                    self.value = text;
                }
                Effects::none()
            }
        }

        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Field {
            value: "ab".to_owned(),
        };
        host.mount(&mut app).unwrap();
        assert!(host.composition_start().is_empty());

        let events = host.composition_update("に");
        for event in events {
            host.dispatch(&mut app, event).unwrap();
        }
        assert_eq!(app.value, "abに");

        let events = host.composition_update("日本");
        for event in events {
            host.dispatch(&mut app, event).unwrap();
        }
        assert_eq!(app.value, "ab日本", "the preview is replaced, not appended");

        assert!(host.composition_end("日本").is_empty());
        host.dispatch_key_with(&mut app, KeyChord::new(KeyCode::Char('!')), &NoopBroker)
            .unwrap();
        assert_eq!(
            app.value, "ab日本!",
            "the caret stays after the composition"
        );
    }

    #[test]
    fn state_serializes_to_json() {
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Static { element: buttons() };
        host.mount(&mut app).unwrap();
        let value = serde_json::to_value(host.state()).unwrap();
        assert_eq!(value["theme"], "dark");
        assert_eq!(value["palette"]["surface"], "#0f1419");
        assert_eq!(value["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(value["nodes"][1]["kind"], "button");
    }

    #[test]
    fn an_ignored_update_does_not_advance_the_revision() {
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Static { element: buttons() };
        host.mount(&mut app).unwrap();
        let revision = host.revision();
        let tree = host.tree().unwrap().clone();
        host.apply(Update::new(tree, Effects::none())).unwrap();
        assert_eq!(host.revision(), revision);
    }

    #[test]
    fn a_click_activates_a_button() {
        let mut host = WebHost::new(context(320.0, 200.0)).unwrap();
        let mut app = Static { element: buttons() };
        host.mount(&mut app).unwrap();
        let one = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.key == Some(1))
            .map(|node| node.id)
            .unwrap();
        let rect = host.snapped().unwrap().rects[one.index()];
        let x = rect.x as f32 + rect.width as f32 / 2.0;
        let y = rect.y as f32 + rect.height as f32 / 2.0;
        let events = host.click(x, y);
        assert!(
            events
                .iter()
                .any(|event| event.kind == EventKind::Activate && event.action == Some(10))
        );
        assert_eq!(host.focused(), Some(one));
    }

    struct NoopBroker;
    impl Broker for NoopBroker {
        fn call(&self, _request: &CallRequest) -> Outcome {
            Outcome::error(ErrorCode::NotSupported, "no broker")
        }
    }
}
