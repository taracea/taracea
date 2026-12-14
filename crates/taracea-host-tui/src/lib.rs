//! The terminal host: a cell renderer, focus and portable key routing.
//!
//! The host consumes a validated semantic tree, asks [`taracea_layout`] for
//! logical geometry, snaps it to cells and paints a reusable [`Screen`]. It also
//! owns focus across updates: focus is keyed by node identity, never by the
//! frame-local [`NodeId`].
//!
//! This is the Phase 3 renderer. The terminal backend (raw mode, alternate
//! screen and `crossterm` input) and the shared command trace are layered around
//! it; the painting and focus rules here are backend-independent and testable
//! without a TTY.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

mod cell;
mod render;
pub mod terminal;
mod theme;

use taracea_core::prelude::*;
use taracea_host_core::focus::FocusAnchor;
use taracea_host_core::scroll::ScrollWindow;
use taracea_host_core::{Broker, create_all, diff, focus, push_geometry, push_theme, scroll};
use taracea_layout::{
    Layout, LayoutRequest, MonospaceMetrics, SnappedLayout, compute_validated, snap_cells,
};

pub use cell::{Attrs, Cell, Color, Screen, Style};
pub use taracea_host_core::Command;
pub use taracea_host_core::Token;
pub use terminal::{
    TerminalError, TerminalOptions, run, run_new, run_new_with, run_new_with_broker, run_with,
    run_with_broker,
};
pub use theme::Palette;

/// Why the terminal host rejected a context or update.
#[derive(Clone, Debug, PartialEq)]
pub enum TuiError {
    /// The context is not for the terminal medium.
    NotTui,
    /// A terminal context must carry cell metrics.
    MissingCellMetrics,
    /// The viewport is not a finite, non-negative size.
    Viewport {
        /// Requested width.
        width: f32,
        /// Requested height.
        height: f32,
    },
    /// A cell size must be a finite, positive size.
    Cell {
        /// Requested width.
        width: f32,
        /// Requested height.
        height: f32,
    },
    /// The viewport is smaller than one cell.
    EmptyGrid,
    /// The produced tree is invalid.
    Tree(ValidationError),
    /// The produced effect list is invalid.
    Effects(ValidationError),
    /// The shared layout engine rejected the tree or the metrics.
    Layout(taracea_layout::LayoutError),
    /// Calls kept producing new calls past the synchronous budget.
    EffectLoop,
}

impl std::fmt::Display for TuiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotTui => f.write_str("the terminal host needs a tui context"),
            Self::MissingCellMetrics => f.write_str("the tui context has no cell metrics"),
            Self::Viewport { width, height } => {
                write!(f, "invalid viewport: {width} x {height}")
            }
            Self::Cell { width, height } => write!(f, "invalid cell: {width} x {height}"),
            Self::EmptyGrid => f.write_str("the viewport is smaller than one cell"),
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Effects(error) => write!(f, "invalid effects: {error}"),
            Self::Layout(error) => write!(f, "layout: {error}"),
            Self::EffectLoop => f.write_str("effects kept producing calls"),
        }
    }
}

impl std::error::Error for TuiError {}

/// A terminal host owning the committed tree, geometry, focus and screen.
#[derive(Clone, Debug)]
pub struct TuiHost {
    context: Context,
    limits: Limits,
    cell: CellMetrics,
    metrics: MonospaceMetrics,
    tree: Option<Tree>,
    layout: Option<Layout>,
    snapped: Option<SnappedLayout>,
    screen: Screen,
    palette: Palette,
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
    resolved_theme: Option<(Theme, ColorProfile)>,
    clipboard: Option<String>,
    frame: u64,
}

#[derive(Clone, Debug)]
struct EditState {
    anchor: FocusAnchor,
    text: String,
    caret: usize,
    selection_anchor: usize,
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

    fn selected_text(&self) -> Option<&str> {
        self.selection().map(|(start, end)| &self.text[start..end])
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

#[derive(Clone, PartialEq, Eq, Debug)]
enum EditKey {
    Ignored,
    Consumed,
    Change(String),
    Submit(String),
}

impl TuiHost {
    /// Creates a terminal host with the V1 limits.
    ///
    /// # Errors
    ///
    /// Returns an error when the context is not a terminal, has no cell metrics
    /// or has a viewport smaller than one cell.
    pub fn new(context: Context) -> Result<Self, TuiError> {
        Self::with_limits(context, Limits::default())
    }

    /// Creates a terminal host with custom limits.
    ///
    /// # Errors
    ///
    /// Returns an error for the same reasons as [`TuiHost::new`].
    pub fn with_limits(context: Context, limits: Limits) -> Result<Self, TuiError> {
        if context.platform != Platform::Tui {
            return Err(TuiError::NotTui);
        }
        if !context.viewport.width.is_finite()
            || context.viewport.width < 0.0
            || !context.viewport.height.is_finite()
            || context.viewport.height < 0.0
        {
            return Err(TuiError::Viewport {
                width: context.viewport.width,
                height: context.viewport.height,
            });
        }
        let cell = context.cell.ok_or(TuiError::MissingCellMetrics)?;
        if !cell.width.is_finite()
            || cell.width <= 0.0
            || !cell.height.is_finite()
            || cell.height <= 0.0
        {
            return Err(TuiError::Cell {
                width: cell.width,
                height: cell.height,
            });
        }
        let width = (context.viewport.width / cell.width).floor() as usize;
        let height = (context.viewport.height / cell.height).floor() as usize;
        if width == 0 || height == 0 {
            return Err(TuiError::EmptyGrid);
        }
        Ok(Self {
            metrics: MonospaceMetrics::new(cell),
            palette: Palette::resolve(context.theme, context.color),
            context,
            limits,
            cell,
            tree: None,
            layout: None,
            snapped: None,
            screen: Screen::new(width, height),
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
            clipboard: None,
            frame: 0,
        })
    }

    /// The context passed to every `view` and `update`.
    #[must_use]
    pub const fn context(&self) -> &Context {
        &self.context
    }

    /// The cell size used for snapping and painting.
    #[must_use]
    pub const fn cell(&self) -> CellMetrics {
        self.cell
    }

    /// The theme and color profile resolved for this host.
    #[must_use]
    pub const fn palette(&self) -> Palette {
        self.palette
    }

    /// The last committed tree.
    #[must_use]
    pub const fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The logical geometry of the last committed tree.
    #[must_use]
    pub const fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }

    /// The cell-snapped geometry of the last committed tree.
    #[must_use]
    pub const fn snapped(&self) -> Option<&SnappedLayout> {
        self.snapped.as_ref()
    }

    /// The current frame.
    #[must_use]
    pub const fn screen(&self) -> &Screen {
        &self.screen
    }

    /// The effects of the last update.
    #[must_use]
    pub const fn effects(&self) -> &Effects {
        &self.effects
    }

    /// The logical commands of the last committed frame.
    #[must_use]
    pub fn trace(&self) -> &[Command] {
        &self.trace
    }

    /// A monotonic counter of committed frames.
    ///
    /// Terminal sessions use it to avoid redrawing when an input event changed
    /// nothing.
    #[must_use]
    pub const fn frame(&self) -> u64 {
        self.frame
    }

    /// The focused node in the current tree.
    #[must_use]
    pub const fn focused(&self) -> Option<NodeId> {
        self.focus
    }

    /// The selected byte range in the focused textbox, when any.
    #[must_use]
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.edit.as_ref().and_then(EditState::selection)
    }

    /// Focus events produced by the host and not yet delivered to an app.
    #[must_use]
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Text the host copied to the clipboard and the backend has not written
    /// yet.
    ///
    /// The terminal backend drains this and emits OSC 52; the host keeps no
    /// platform dependency.
    #[must_use]
    pub fn take_clipboard(&mut self) -> Option<String> {
        self.clipboard.take()
    }

    /// Mounts the first tree and applies autofocus.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list or layout failure.
    pub fn mount<A: App>(&mut self, app: &mut A) -> Result<&Screen, TuiError> {
        let context = self.context.clone();
        let update = app.start_update(&context);
        self.apply_inner(update, true)?;
        self.deliver_pending(app)?;
        Ok(&self.screen)
    }

    /// Mounts the first tree and executes its initial `call` effects.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list, layout failure or a call
    /// cascade that exceeds the budget.
    pub fn mount_with<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        broker: &B,
    ) -> Result<&Screen, TuiError> {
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
        result?;
        Ok(&self.screen)
    }

    /// Applies one event and commits the next frame.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list or layout failure.
    pub fn dispatch<A: App>(&mut self, app: &mut A, event: Event) -> Result<&Screen, TuiError> {
        let context = self.context.clone();
        let update = app.update_to_tree(event, &context);
        self.apply(update)?;
        self.deliver_pending(app)?;
        Ok(&self.screen)
    }

    /// Applies one event and executes its `call` effects through the broker.
    ///
    /// Calls are synchronous in this slice: the broker returns an outcome, the
    /// host delivers it as a `result` event, and the app may issue another call.
    /// Other effects remain host-owned or deferred.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list, layout failure or a call
    /// cascade that exceeds the budget.
    pub fn dispatch_with<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        event: Event,
        broker: &B,
    ) -> Result<&Screen, TuiError> {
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
        result?;
        Ok(&self.screen)
    }

    fn queue_effects(&mut self, effects: &Effects) {
        if self.context.host_features.clipboard {
            for effect in effects.as_slice() {
                if let Effect::Clipboard(text) = effect {
                    self.clipboard = Some(text.clone());
                }
            }
        }
        if self.capture_effects {
            self.effect_queue.extend(effects.as_slice().iter().cloned());
        }
    }

    fn deliver_effects<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        broker: &B,
    ) -> Result<(), TuiError> {
        // A result can produce another call. The budget keeps a broker/app loop
        // from spinning the host; call graphs deeper than this are a bug.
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
        Err(TuiError::EffectLoop)
    }

    /// Routes one portable key chord through host-owned focus and activation.
    ///
    /// The returned events are already reflected in the focus ring. The caller
    /// delivers them to the app, usually through [`TuiHost::dispatch`] or
    /// [`TuiHost::dispatch_key`].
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
                    self.repaint(false, &[]);
                    return Vec::new();
                }
                KeyCode::Char('c') => {
                    self.copy_selection();
                    return Vec::new();
                }
                KeyCode::Char('x') => {
                    if self.context.host_features.clipboard {
                        let events = self.cut_selection(focused);
                        if !events.is_empty() {
                            self.repaint(false, &[]);
                        }
                        return events;
                    }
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
                    self.repaint(false, &[]);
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

    fn select_all(&mut self) {
        if let Some(edit) = self.edit.as_mut() {
            edit.selection_anchor = 0;
            edit.caret = edit.text.len();
        }
    }

    fn copy_selection(&mut self) {
        if !self.context.host_features.clipboard {
            return;
        }
        let text = self
            .edit
            .as_ref()
            .and_then(EditState::selected_text)
            .map(str::to_owned);
        if let Some(text) = text {
            self.clipboard = Some(text);
        }
    }

    fn cut_selection(&mut self, focused: NodeId) -> Vec<Event> {
        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };
        let Some(edit) = self.edit.as_mut() else {
            return Vec::new();
        };
        let Some(text) = edit.selected_text().map(str::to_owned) else {
            return Vec::new();
        };
        edit.delete_selection();
        self.clipboard = Some(text);
        let value = edit.text.clone();
        vec![targeted(tree, EventKind::Change, focused).with_payload(EventPayload::Text(value))]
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
        let Some(tree) = self.tree.as_ref() else {
            return Vec::new();
        };
        if tree
            .node(focused)
            .is_none_or(|node| node.kind != Kind::TextBox)
        {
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
        vec![targeted(tree, EventKind::Change, focused).with_payload(EventPayload::Text(value))]
    }

    /// Routes one chord and delivers every resulting event to the app.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list or layout failure.
    pub fn dispatch_key<A: App>(
        &mut self,
        app: &mut A,
        chord: KeyChord,
    ) -> Result<&Screen, TuiError> {
        for event in self.key(chord) {
            self.dispatch(app, event)?;
        }
        Ok(&self.screen)
    }

    /// Routes one chord, delivers its events and executes their calls.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list, layout failure or call-loop
    /// error.
    pub fn dispatch_key_with<A: App, B: Broker>(
        &mut self,
        app: &mut A,
        chord: KeyChord,
        broker: &B,
    ) -> Result<&Screen, TuiError> {
        for event in self.key(chord) {
            self.dispatch_with(app, event, broker)?;
        }
        Ok(&self.screen)
    }

    /// Routes a pointer move and returns enter or leave events.
    ///
    /// Coordinates are logical viewport units. Moves that stay inside the same
    /// node are coalesced: the host records the new position but emits nothing,
    /// so a high-rate mouse cannot force a full app update per pixel. The last
    /// position is remembered so a tree change under a stationary pointer can
    /// refresh hover.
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
    ///
    /// A textbox is focused but not activated. Otherwise the host walks from the
    /// target up to the nearest enabled ancestor with an action, so clicking a
    /// cell inside an actionable row opens the row.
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
    ///
    /// `lines` is positive to reveal content further down. Returns the hover
    /// events caused by content moving under a stationary pointer.
    pub fn wheel(&mut self, x: f32, y: f32, lines: i32) -> Vec<Event> {
        self.scroll_at(x, y, 0, lines.saturating_mul(WHEEL_LINES))
    }

    /// Scrolls the nearest scroll container horizontally.
    ///
    /// `columns` is positive to reveal content further right. Returns the hover
    /// events caused by content moving under a stationary pointer.
    pub fn wheel_h(&mut self, x: f32, y: f32, columns: i32) -> Vec<Event> {
        self.scroll_at(x, y, columns.saturating_mul(WHEEL_COLUMNS), 0)
    }

    fn scroll_at(&mut self, x: f32, y: f32, dx: i32, dy: i32) -> Vec<Event> {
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
        self.repaint(false, &[(container, next_x, next_y)]);
        self.hover_events(x, y)
    }

    /// The node currently under the pointer, if the pointer is over the tree.
    #[must_use]
    pub const fn hovered(&self) -> Option<NodeId> {
        self.hover
    }

    /// Focuses the next focusable node, wrapping at the end.
    #[must_use]
    pub fn focus_next(&mut self) -> Vec<Event> {
        self.move_focus(true)
    }

    /// Focuses the previous focusable node, wrapping at the start.
    #[must_use]
    pub fn focus_previous(&mut self) -> Vec<Event> {
        self.move_focus(false)
    }

    /// Focuses a node when it is focusable and enabled.
    ///
    /// Returns the focus/blur events and whether focus moved.
    pub fn focus_node(&mut self, node: NodeId) -> (bool, Vec<Event>) {
        let Some(tree) = self.tree.as_ref() else {
            return (false, Vec::new());
        };
        let disabled = focus::disabled_flags(tree);
        if !focus::is_focusable(tree, node, &disabled) {
            return (false, Vec::new());
        }
        let events = self.set_focus(Some(node));
        (self.focus == Some(node), events)
    }

    /// Removes focus, returning the blur event when one is due.
    pub fn blur(&mut self) -> Vec<Event> {
        self.set_focus(None)
    }

    /// Applies one update, validates it, updates focus and paints the frame.
    ///
    /// When the tree is equal and the viewport has not changed, the previous
    /// layout and snapped geometry are reused; only the focus ring and the
    /// frame are rebuilt.
    ///
    /// Focus events caused by a target disappearing are queued, not delivered;
    /// call [`TuiHost::take_events`] or use [`TuiHost::dispatch`], which
    /// delivers them. Apply does not destroy the previous frame when validation
    /// or layout fails.
    ///
    /// # Errors
    ///
    /// Returns the first invalid tree, effect list or layout failure.
    pub fn apply(&mut self, update: Update) -> Result<&Screen, TuiError> {
        self.apply_inner(update, false)?;
        Ok(&self.screen)
    }

    /// Changes the resolved theme and color profile and repaints the frame.
    ///
    /// The next trace emits a `theme` command when either value changed. The
    /// caller normally follows this by delivering a `context` event so the app
    /// sees the new resolved theme.
    pub fn set_theme(&mut self, theme: Theme, color: ColorProfile) -> &Screen {
        if self.context.theme != theme || self.context.color != color {
            self.context.theme = theme;
            self.context.color = color;
            self.palette = Palette::resolve(theme, color);
            self.repaint(false, &[]);
        }
        &self.screen
    }

    /// Resizes the content viewport and recomputes the current tree.
    ///
    /// Focus, identity and the last tree survive a resize. The app hears about
    /// the new context through its next `context` event; this method only
    /// commits the interim frame.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid viewport or a layout failure.
    pub fn resize(&mut self, viewport: Size) -> Result<(), TuiError> {
        if !viewport.width.is_finite()
            || viewport.width < 0.0
            || !viewport.height.is_finite()
            || viewport.height < 0.0
        {
            return Err(TuiError::Viewport {
                width: viewport.width,
                height: viewport.height,
            });
        }
        let width = (viewport.width / self.cell.width).floor() as usize;
        let height = (viewport.height / self.cell.height).floor() as usize;
        if width == 0 || height == 0 {
            return Err(TuiError::EmptyGrid);
        }

        let layout = match self.tree.as_ref() {
            Some(tree) => Some(
                compute_validated(LayoutRequest {
                    tree,
                    viewport,
                    metrics: &self.metrics,
                })
                .map_err(TuiError::Layout)?,
            ),
            None => None,
        };
        let snapped = match (self.tree.as_ref(), layout.as_ref()) {
            (Some(tree), Some(layout)) => {
                Some(snap_cells(layout, tree, self.cell).map_err(TuiError::Layout)?)
            }
            _ => None,
        };

        self.context.viewport = viewport;
        self.screen = Screen::new(width, height);
        self.layout = layout;
        self.snapped = snapped;
        let changes = match (self.tree.as_ref(), self.snapped.as_ref()) {
            (Some(tree), Some(snapped)) => scroll::reconcile(tree, snapped, &mut self.scroll),
            _ => {
                self.scroll.clear();
                Vec::new()
            }
        };
        if self.tree.is_some() {
            self.repaint(false, &changes);
            self.queue_hover();
        } else {
            self.trace.clear();
        }
        Ok(())
    }

    fn apply_inner(&mut self, update: Update, initial: bool) -> Result<(), TuiError> {
        update
            .tree
            .validate_with(&self.limits)
            .map_err(TuiError::Tree)?;
        update
            .effects
            .validate_with(&self.limits)
            .map_err(TuiError::Effects)?;

        let old_tree = self.tree.as_ref();
        let old_order = old_tree.map(focus::order).unwrap_or_default();
        let old_index = self
            .focus
            .and_then(|focused| old_order.iter().position(|node| *node == focused));
        let old_focus = self.focus;
        let old_anchor = old_tree.and_then(|tree| {
            let parents = focus::parents(tree);
            self.focus.and_then(|id| focus::anchor(tree, &parents, id))
        });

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

        // An app update that leaves the view identical must not force a layout
        // or a repaint. Pointer moves and ignored keys are the common case.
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

        let reusable = self.tree.as_ref() == Some(&update.tree)
            && self
                .layout
                .as_ref()
                .is_some_and(|layout| layout.viewport == self.context.viewport)
            && self.snapped.is_some();

        if reusable {
            enqueue_focus_events(
                &mut self.events,
                old_tree,
                old_focus,
                &update.tree,
                next_focus,
            );
            let layout = self.layout.as_ref().expect("checked above");
            let snapped = self.snapped.as_ref().expect("checked above");
            let scroll_changes = prepare_scroll(
                &update.tree,
                snapped,
                &mut self.scroll,
                old_focus,
                next_focus,
                &update.effects,
            );
            let view = scroll::ScrollView::build(
                &update.tree,
                snapped,
                &self.scroll,
                self.screen.width(),
                self.screen.height(),
            );
            let mut trace = std::mem::take(&mut self.scratch);
            trace.clear();
            push_geometry(&update.tree, layout, &mut trace);
            if old_focus != next_focus {
                trace.push(Command::Focus {
                    node: next_focus.map(|id| id.0),
                });
            }
            push_scroll(&scroll_changes, self.cell, &mut trace);
            push_theme(
                self.context.theme,
                self.context.color,
                &mut self.resolved_theme,
                &mut trace,
            );
            trace.push(Command::Paint);
            self.edit = edit_for(&update.tree, next_focus, self.edit.as_ref());
            self.screen.fill(self.palette.surface());
            render::paint(
                &mut self.screen,
                &update.tree,
                snapped,
                next_focus,
                self.edit.as_ref().map(|edit| edit.caret),
                self.edit.as_ref().and_then(EditState::selection),
                &view,
                self.palette,
            );
            self.focus = next_focus;
            self.tree = Some(update.tree);
            self.queue_effects(&update.effects);
            self.effects = update.effects;
            self.scratch = std::mem::replace(&mut self.trace, trace);
            self.queue_hover();
            self.frame = self.frame.wrapping_add(1);
            return Ok(());
        }

        let layout = compute_validated(LayoutRequest {
            tree: &update.tree,
            viewport: self.context.viewport,
            metrics: &self.metrics,
        })
        .map_err(TuiError::Layout)?;
        let snapped = snap_cells(&layout, &update.tree, self.cell).map_err(TuiError::Layout)?;
        let scroll_changes = prepare_scroll(
            &update.tree,
            &snapped,
            &mut self.scroll,
            old_focus,
            next_focus,
            &update.effects,
        );
        let view = scroll::ScrollView::build(
            &update.tree,
            &snapped,
            &self.scroll,
            self.screen.width(),
            self.screen.height(),
        );

        enqueue_focus_events(
            &mut self.events,
            old_tree,
            old_focus,
            &update.tree,
            next_focus,
        );

        let mut trace = std::mem::take(&mut self.scratch);
        trace.clear();
        match old_tree {
            Some(previous) => diff(previous, &update.tree, &mut trace),
            None => create_all(&update.tree, &mut trace),
        }
        push_geometry(&update.tree, &layout, &mut trace);
        if old_focus != next_focus {
            trace.push(Command::Focus {
                node: next_focus.map(|id| id.0),
            });
        }
        push_scroll(&scroll_changes, self.cell, &mut trace);
        push_theme(
            self.context.theme,
            self.context.color,
            &mut self.resolved_theme,
            &mut trace,
        );
        trace.push(Command::Paint);

        self.edit = edit_for(&update.tree, next_focus, self.edit.as_ref());
        self.screen.fill(self.palette.surface());
        render::paint(
            &mut self.screen,
            &update.tree,
            &snapped,
            next_focus,
            self.edit.as_ref().map(|edit| edit.caret),
            self.edit.as_ref().and_then(EditState::selection),
            &view,
            self.palette,
        );
        self.tree = Some(update.tree);
        self.layout = Some(layout);
        self.snapped = Some(snapped);
        self.focus = next_focus;
        self.queue_effects(&update.effects);
        self.effects = update.effects;
        self.scratch = std::mem::replace(&mut self.trace, trace);
        self.queue_hover();
        self.frame = self.frame.wrapping_add(1);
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
        let edit = self
            .tree
            .as_ref()
            .and_then(|tree| edit_for(tree, next, self.edit.as_ref()));
        self.edit = edit;
        let change = self.reveal_focused();
        let changes: Vec<_> = change.into_iter().collect();
        self.repaint(old != next, &changes);
        self.queue_hover();
        events
    }

    fn repaint(&mut self, focus_changed: bool, scroll_changes: &[(NodeId, i32, i32)]) {
        let (Some(tree), Some(layout), Some(snapped)) = (
            self.tree.as_ref(),
            self.layout.as_ref(),
            self.snapped.as_ref(),
        ) else {
            return;
        };
        let view = scroll::ScrollView::build(
            tree,
            snapped,
            &self.scroll,
            self.screen.width(),
            self.screen.height(),
        );
        self.screen.fill(self.palette.surface());
        render::paint(
            &mut self.screen,
            tree,
            snapped,
            self.focus,
            self.edit.as_ref().map(|edit| edit.caret),
            self.edit.as_ref().and_then(EditState::selection),
            &view,
            self.palette,
        );

        let mut trace = std::mem::take(&mut self.scratch);
        trace.clear();
        push_geometry(tree, layout, &mut trace);
        if focus_changed {
            trace.push(Command::Focus {
                node: self.focus.map(|id| id.0),
            });
        }
        push_scroll(scroll_changes, self.cell, &mut trace);
        push_theme(
            self.context.theme,
            self.context.color,
            &mut self.resolved_theme,
            &mut trace,
        );
        trace.push(Command::Paint);
        self.scratch = std::mem::replace(&mut self.trace, trace);
        self.frame = self.frame.wrapping_add(1);
    }

    /// The topmost visible node under a logical point.
    fn hit_test(&self, x: f32, y: f32) -> Option<NodeId> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let tree = self.tree.as_ref()?;
        let snapped = self.snapped.as_ref()?;
        let cx = (x / self.cell.width).floor();
        let cy = (y / self.cell.height).floor();
        if cx < 0.0 || cy < 0.0 {
            return None;
        }
        let cx = cx as i32;
        let cy = cy as i32;
        if cx >= self.screen.width() as i32 || cy >= self.screen.height() as i32 {
            return None;
        }
        let view = scroll::ScrollView::build(
            tree,
            snapped,
            &self.scroll,
            self.screen.width(),
            self.screen.height(),
        );
        for node in tree.nodes.iter().rev() {
            let Some(rect) = snapped.rects.get(node.id.index()) else {
                continue;
            };
            let offset = view.offset(node.id);
            let offset_x = view.offset_x(node.id);
            let x0 = rect.x - offset_x;
            let y0 = rect.y - offset;
            if cx < x0 || cx >= x0 + rect.width || cy < y0 || cy >= y0 + rect.height {
                continue;
            }
            if let Some(clip) = view.clip(node.id)
                && (cx < clip.x0 || cx >= clip.x1 || cy < clip.y0 || cy >= clip.y1)
            {
                continue;
            }
            return Some(node.id);
        }
        None
    }

    /// Recomputes hover after the tree or a scroll offset changed.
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

    fn reveal_focused(&mut self) -> Option<(NodeId, i32, i32)> {
        let focus = self.focus?;
        let tree = self.tree.as_ref()?;
        let snapped = self.snapped.as_ref()?;
        scroll::reveal(tree, snapped, &mut self.scroll, focus, ScrollAlign::Nearest)
    }

    fn scroll_by(&mut self, code: KeyCode) -> bool {
        let Some(focus) = self.focus else {
            return false;
        };
        let (Some(tree), Some(snapped)) = (self.tree.as_ref(), self.snapped.as_ref()) else {
            return false;
        };
        let parents = focus::parents(tree);
        let Some(container) = scroll::nearest(tree, &parents, focus) else {
            return false;
        };
        let max = scroll::max_offset(tree, snapped, container);
        let current = scroll::window_y(tree, &self.scroll, container).unwrap_or(0);
        let rect = snapped.rects[container.index()];
        let page = (rect.height - 1).max(1);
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
        self.repaint(false, &[(container, x, target)]);
        self.queue_hover();
        true
    }

    fn deliver_pending<A: App>(&mut self, app: &mut A) -> Result<(), TuiError> {
        // An update may invalidate the focused node and produce a blur/focus
        // pair. The app can react to those events; bound the cascade so a buggy
        // app cannot spin the host.
        for _ in 0..8 {
            let events = self.take_events();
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
}

fn is_plain(chord: KeyChord, code: KeyCode) -> bool {
    chord.code == code && chord.modifiers.is_empty()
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
        });
    }
    Some(EditState {
        anchor,
        caret: value.len(),
        selection_anchor: value.len(),
        text: value,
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

/// Lines moved by one wheel notch.
const WHEEL_LINES: i32 = 3;
const WHEEL_COLUMNS: i32 = 4;

/// The nearest enabled focusable node at or above `target`.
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

/// The nearest enabled node at or above `target` with an action.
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

fn record_change(changes: &mut Vec<(NodeId, i32, i32)>, change: Option<(NodeId, i32, i32)>) {
    if let Some((id, x, y)) = change {
        changes.retain(|(node, _, _)| *node != id);
        changes.push((id, x, y));
    }
}

fn push_scroll(changes: &[(NodeId, i32, i32)], cell: CellMetrics, trace: &mut Vec<Command>) {
    for (node, x, y) in changes {
        trace.push(Command::Scroll {
            node: node.0,
            x: *x as f32 * cell.width,
            y: *y as f32 * cell.height,
        });
    }
}

fn prepare_scroll(
    tree: &Tree,
    snapped: &SnappedLayout,
    windows: &mut Vec<ScrollWindow>,
    old_focus: Option<NodeId>,
    next_focus: Option<NodeId>,
    effects: &Effects,
) -> Vec<(NodeId, i32, i32)> {
    let mut changes = scroll::reconcile(tree, snapped, windows);
    if old_focus != next_focus
        && let Some(focus) = next_focus
    {
        record_change(
            &mut changes,
            scroll::reveal(tree, snapped, windows, focus, ScrollAlign::Nearest),
        );
    }
    for effect in effects {
        if let Effect::ScrollTo(request) = effect {
            record_change(
                &mut changes,
                scroll::reveal(tree, snapped, windows, request.node, request.align),
            );
        }
    }
    changes
}

fn enqueue_focus_events(
    events: &mut Vec<Event>,
    old_tree: Option<&Tree>,
    old_focus: Option<NodeId>,
    new_tree: &Tree,
    new_focus: Option<NodeId>,
) {
    if old_focus == new_focus {
        return;
    }
    if let (Some(old), Some(tree)) = (old_focus, old_tree) {
        events.push(targeted(tree, EventKind::Blur, old));
    }
    if let Some(new) = new_focus {
        events.push(targeted(new_tree, EventKind::Focus, new));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_conformance::DemoApp;
    use taracea_conformance::app::ACTION_REFRESH;
    use taracea_headless::HeadlessHost;

    fn context(columns: usize, rows: usize) -> Context {
        Context::new(
            Platform::Tui,
            Size::new(columns as f32 * 8.0, rows as f32 * 16.0),
        )
    }

    struct TreeApp {
        element: Element,
        updates: usize,
    }

    impl TreeApp {
        fn new(element: Element) -> Self {
            Self {
                element,
                updates: 0,
            }
        }
    }

    impl App for TreeApp {
        fn init(_context: &Context) -> Self {
            Self::new(Element::new(Kind::Column))
        }

        fn view(&self, _context: &Context) -> Element {
            self.element.clone()
        }

        fn update(&mut self, _event: Event, _context: &Context) -> Effects {
            self.updates += 1;
            Effects::none()
        }
    }

    fn buttons() -> Element {
        Element::new(Kind::Column)
            .child(Element::new(Kind::Button).key(1).text("One").action(10))
            .child(
                Element::new(Kind::Button)
                    .key(2)
                    .text("Two")
                    .action(20)
                    .disabled(true),
            )
            .child(Element::new(Kind::TextBox).key(3).value("hello").action(30))
            .child(Element::new(Kind::Button).key(4).text("Four").action(40))
    }

    fn center(host: &TuiHost, id: NodeId) -> (f32, f32) {
        let rect = host.snapped().unwrap().rects[id.index()];
        let cell = host.cell();
        (
            (rect.x as f32 + rect.width as f32 / 2.0) * cell.width,
            (rect.y as f32 + rect.height as f32 / 2.0) * cell.height,
        )
    }

    #[test]
    fn a_click_focuses_and_activates_an_actionable_node() {
        let context = context(30, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let one = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.key == Some(1))
            .map(|node| node.id)
            .unwrap();
        let (x, y) = center(&host, one);
        let events = host.click(x, y);
        assert!(events.iter().any(|event| {
            event.kind == EventKind::Focus && event.node == Some(one) && event.action == Some(10)
        }));
        assert!(events.iter().any(|event| {
            event.kind == EventKind::Activate && event.node == Some(one) && event.action == Some(10)
        }));
        assert_eq!(host.focused(), Some(one));
    }

    #[test]
    fn a_click_on_a_disabled_button_does_nothing() {
        let context = context(30, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let two = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.key == Some(2))
            .map(|node| node.id)
            .unwrap();
        let (x, y) = center(&host, two);
        let events = host.click(x, y);
        assert!(events.is_empty(), "{events:?}");
    }

    #[test]
    fn a_click_on_a_textbox_focuses_without_activating() {
        let context = context(30, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let field = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.key == Some(3))
            .map(|node| node.id)
            .unwrap();
        let (x, y) = center(&host, field);
        let events = host.click(x, y);
        assert!(events.iter().any(|event| event.kind == EventKind::Focus));
        assert!(!events.iter().any(|event| event.kind == EventKind::Activate));
        assert_eq!(host.focused(), Some(field));
    }

    #[test]
    fn a_click_on_a_cell_focuses_the_actionable_row() {
        let element = Element::new(Kind::Column).child(
            Element::new(Kind::Row)
                .key(1)
                .focusable(true)
                .action(7)
                .child(Element::new(Kind::Text).key(2).role(Role::Cell).text("row")),
        );
        let context = context(30, 10);
        let mut app = TreeApp::new(element);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let tree = host.tree().unwrap().clone();
        let row = tree
            .nodes
            .iter()
            .find(|node| node.key == Some(1))
            .unwrap()
            .id;
        let cell = tree
            .nodes
            .iter()
            .find(|node| node.key == Some(2))
            .unwrap()
            .id;
        let (x, y) = center(&host, cell);
        let events = host.click(x, y);
        assert_eq!(host.focused(), Some(row));
        assert!(events.iter().any(|event| {
            event.kind == EventKind::Activate && event.node == Some(row) && event.action == Some(7)
        }));
    }

    #[test]
    fn pointer_moves_emit_enter_and_leave_but_coalesce_moves() {
        let context = context(30, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let tree = host.tree().unwrap().clone();
        let one = tree
            .nodes
            .iter()
            .find(|node| node.key == Some(1))
            .unwrap()
            .id;
        let four = tree
            .nodes
            .iter()
            .find(|node| node.key == Some(4))
            .unwrap()
            .id;
        let (x1, y1) = center(&host, one);
        let (x4, y4) = center(&host, four);

        let events = host.pointer(x1, y1);
        assert!(matches!(
            events.as_slice(),
            [Event {
                payload: EventPayload::Pointer(PointerEvent {
                    transition: PointerTransition::Enter,
                    ..
                }),
                ..
            }]
        ));
        assert!(host.pointer(x1 + 1.0, y1).is_empty());
        assert_eq!(host.hovered(), Some(one));
        let events = host.pointer(x4, y4);
        assert_eq!(events.len(), 2);
        assert!(matches!(
            events[0].payload,
            EventPayload::Pointer(PointerEvent {
                transition: PointerTransition::Leave,
                ..
            })
        ));
        assert!(matches!(
            events[1].payload,
            EventPayload::Pointer(PointerEvent {
                transition: PointerTransition::Enter,
                ..
            })
        ));
        assert_eq!(host.hovered(), Some(four));
    }

    #[test]
    fn a_small_frame_is_stable() {
        let context = context(8, 3);
        let mut app =
            TreeApp::new(Element::new(Kind::Column).child(Element::new(Kind::Text).text("Hi")));
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert_eq!(host.screen().text(), "Hi      \n        \n        ");
        assert_eq!(
            host.screen().to_ansi(),
            "\x1b[HHi      \x1b[2;1H        \x1b[3;1H        \x1b[0m"
        );
    }

    #[test]
    fn renders_the_demo_to_cells() {
        let context = context(80, 24);
        let mut app = DemoApp::init(&context);
        let mut host = TuiHost::new(context).unwrap();
        let screen = host.mount(&mut app).unwrap();
        let text = screen.text();
        assert!(text.contains("Files"), "{text}");
        assert!(text.contains("Refresh"), "{text}");
        assert!(text.contains("Local"), "{text}");
        assert!(text.contains("alpha"), "{text}");
        assert!(text.contains("3 items"), "{text}");
        assert_eq!(screen.width(), 80);
        assert_eq!(screen.height(), 24);
    }

    #[test]
    fn truncates_text_at_the_box_with_an_ellipsis() {
        let context = context(10, 2);
        let mut app = TreeApp::new(
            Element::new(Kind::Column)
                .child(Element::new(Kind::Text).text("abcdefghij").max_width(40.0)),
        );
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert!(host.screen().text().starts_with("abcd…"));
    }

    #[test]
    fn wide_text_truncates_one_glyph_at_a_time() {
        let context = context(10, 2);
        let mut app = TreeApp::new(
            Element::new(Kind::Column)
                .child(Element::new(Kind::Text).text("日本語").max_width(40.0)),
        );
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let text = host.screen().text();
        assert!(text.starts_with("日 本 …"), "{text:?}");
    }

    #[test]
    fn tab_wraps_and_skips_disabled_nodes() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert_eq!(host.focused(), None);

        let events = host.key(KeyChord::new(KeyCode::Tab));
        assert_eq!(host.focused(), Some(NodeId(1)));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::Focus);

        let _ = host.key(KeyChord::new(KeyCode::Tab));
        assert_eq!(
            host.focused(),
            Some(NodeId(3)),
            "the disabled button is skipped"
        );

        let _ = host.key(KeyChord::new(KeyCode::Tab));
        assert_eq!(host.focused(), Some(NodeId(4)));

        let _ = host.key(KeyChord::new(KeyCode::Tab));
        assert_eq!(host.focused(), Some(NodeId(1)), "Tab wraps forward");

        let shift_tab = KeyChord::new(KeyCode::Tab).with_modifiers(Modifiers {
            shift: true,
            ..Modifiers::NONE
        });
        let _ = host.key(shift_tab);
        assert_eq!(host.focused(), Some(NodeId(4)), "Shift+Tab wraps backward");
    }

    #[test]
    fn autofocus_picks_the_first_request() {
        let context = context(40, 10);
        let mut app = TreeApp::new(
            Element::new(Kind::Column)
                .child(Element::new(Kind::Button).text("first"))
                .child(Element::new(Kind::Button).autofocus(true).text("chosen")),
        );
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert_eq!(host.focused(), Some(NodeId(2)));
        assert_eq!(app.updates, 1, "autofocus is delivered as a focus event");
    }

    #[test]
    fn enter_activates_the_focused_button_with_key_and_action() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));

        let events = host.key(KeyChord::new(KeyCode::Enter));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::Activate);
        assert_eq!(events[0].node, Some(NodeId(1)));
        assert_eq!(events[0].key, Some(1));
        assert_eq!(events[0].action, Some(10));
    }

    #[test]
    fn enter_in_a_textbox_submits_the_value() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(3));

        let events = host.key(KeyChord::new(KeyCode::Enter));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::Submit);
        assert_eq!(events[0].payload, EventPayload::Text("hello".to_owned()));
    }

    #[test]
    fn space_activates_buttons_but_is_a_key_elsewhere() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();

        host.focus_node(NodeId(1));
        let events = host.key(KeyChord::new(KeyCode::Space));
        assert_eq!(events[0].kind, EventKind::Activate);

        host.focus_node(NodeId(3));
        let events = host.key(KeyChord::new(KeyCode::Space));
        assert_eq!(events[0].kind, EventKind::Change);
    }

    #[test]
    fn plain_chords_are_not_consumed() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));

        let chord = KeyChord::new(KeyCode::Char('x'));
        let events = host.key(chord);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::Key);
        assert_eq!(events[0].node, Some(NodeId(1)));
        assert_eq!(events[0].payload, EventPayload::Key(chord));
    }

    #[test]
    fn a_disabled_node_cannot_be_focused() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let (moved, events) = host.focus_node(NodeId(2));
        assert!(!moved);
        assert!(events.is_empty());
        assert_eq!(host.focused(), None);
    }

    #[test]
    fn focus_follows_a_key_when_rows_reorder() {
        struct Reorder {
            reversed: bool,
        }

        impl App for Reorder {
            fn init(_context: &Context) -> Self {
                Self { reversed: false }
            }

            fn view(&self, _context: &Context) -> Element {
                let first = Element::new(Kind::Button).key(1).text("Alpha");
                let second = Element::new(Kind::Button).key(2).text("Beta");
                let root = Element::new(Kind::Column);
                if self.reversed {
                    root.child(second).child(first)
                } else {
                    root.child(first).child(second)
                }
            }

            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if event.kind == EventKind::Activate {
                    self.reversed = true;
                }
                Effects::none()
            }
        }

        let context = context(40, 10);
        let mut app = Reorder { reversed: false };
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(2));
        assert_eq!(host.focused(), Some(NodeId(2)));

        host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert_eq!(host.focused(), Some(NodeId(1)), "Beta moved to the front");
    }

    #[test]
    fn focus_moves_forward_when_the_focused_node_disappears() {
        struct Vanish {
            show: bool,
        }

        impl App for Vanish {
            fn init(_context: &Context) -> Self {
                Self { show: true }
            }

            fn view(&self, _context: &Context) -> Element {
                let mut root = Element::new(Kind::Column)
                    .child(Element::new(Kind::Button).key(1).text("Keep"));
                if self.show {
                    root = root.child(Element::new(Kind::Button).key(2).text("Gone"));
                }
                root
            }

            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if event.kind == EventKind::Activate {
                    self.show = false;
                }
                Effects::none()
            }
        }

        let context = context(40, 10);
        let mut app = Vanish { show: true };
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(2));

        host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert_eq!(host.focused(), Some(NodeId(1)));
    }

    #[test]
    fn a_focus_effect_moves_focus_after_the_tree_is_mounted() {
        struct FocusOnUpdate;

        impl App for FocusOnUpdate {
            fn init(_context: &Context) -> Self {
                Self
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column)
                    .child(Element::new(Kind::Button).key(1).text("One"))
                    .child(Element::new(Kind::Button).key(2).text("Two"))
            }

            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if event.kind == EventKind::Activate {
                    Effects::none().with(Effect::focus(NodeId(2)))
                } else {
                    Effects::none()
                }
            }
        }

        let context = context(40, 10);
        let mut app = FocusOnUpdate;
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert_eq!(host.focused(), Some(NodeId(2)));
    }

    #[test]
    fn the_focus_ring_uses_the_focus_token() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));
        assert!(host.screen().to_ansi().contains("\x1b[104m"));
        host.blur();
        assert!(!host.screen().to_ansi().contains("\x1b[104m"));
    }

    #[test]
    fn a_mono_focus_ring_is_reverse_video() {
        let mut context = context(40, 10);
        context.color = ColorProfile::Mono;
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));
        assert!(host.screen().to_ansi().contains("\x1b[7m"));
        host.blur();
        assert!(!host.screen().to_ansi().contains("\x1b[7m"));
    }

    #[test]
    fn a_truecolor_theme_paints_surface_text_and_accent() {
        let element = Element::new(Kind::Column)
            .child(Element::new(Kind::Heading).text("Files"))
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("Local")
                    .selected(true),
            )
            .child(Element::new(Kind::Text).role(Role::Status).text("idle"));
        let mut context = context(30, 6);
        context.theme = Theme::Dark;
        context.color = ColorProfile::Truecolor;
        let mut app = TreeApp::new(element);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();

        let ansi = host.screen().to_ansi();
        assert!(ansi.contains("\x1b[48;2;15;20;25m"), "surface background");
        assert!(ansi.contains("\x1b[38;2;230;237;243m"), "primary text");
        assert!(ansi.contains("\x1b[48;2;76;154;255m"), "accent background");
        let heading = host.screen().get(0, 0).unwrap();
        assert_eq!(heading.bg, Color::Rgb(15, 20, 25));
        assert_eq!(heading.fg, Color::Rgb(230, 237, 243));
        let tab = host.screen().get(0, 1).unwrap();
        assert_eq!(tab.fg, Color::Rgb(8, 17, 26));
        assert_eq!(tab.bg, Color::Rgb(76, 154, 255));
        assert_eq!(host.screen().get(29, 5).unwrap().bg, Color::Rgb(15, 20, 25));
    }

    #[test]
    fn the_theme_command_is_emitted_once_until_it_changes() {
        let context = context(20, 5);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert!(
            host.trace()
                .iter()
                .any(|command| matches!(command, Command::Theme { .. }))
        );

        host.focus_node(NodeId(1));
        assert!(
            !host
                .trace()
                .iter()
                .any(|command| matches!(command, Command::Theme { .. }))
        );

        host.set_theme(Theme::Dark, ColorProfile::Truecolor);
        assert!(host.trace().iter().any(|command| matches!(
            command,
            Command::Theme {
                theme: Theme::Dark,
                color: ColorProfile::Truecolor
            }
        )));
        assert_eq!(host.palette().theme(), Theme::Dark);
    }

    #[test]
    fn an_ignored_update_does_not_commit_a_frame() {
        let context = context(20, 5);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let frame = host.frame();
        let tree = host.tree().unwrap().clone();
        host.apply(Update::new(tree, Effects::none())).unwrap();
        assert_eq!(host.frame(), frame);

        let changed = Element::new(Kind::Column)
            .child(Element::new(Kind::Text).text("new"))
            .build();
        host.apply(Update::new(changed, Effects::none())).unwrap();
        assert!(host.frame() > frame);
    }

    #[test]
    fn effects_only_updates_reuse_the_frame() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let before = host.screen().text();
        let rects = host.layout().unwrap().rects.clone();

        host.dispatch(&mut app, Event::activate(NodeId(0))).unwrap();
        assert_eq!(host.screen().text(), before);
        assert_eq!(host.layout().unwrap().rects, rects);
        assert_eq!(app.updates, 1);
    }

    #[test]
    fn a_textbox_is_edited_locally_and_commits_change_and_submit() {
        struct FieldApp {
            value: String,
            submits: Vec<String>,
        }

        impl App for FieldApp {
            fn init(_context: &Context) -> Self {
                Self {
                    value: String::new(),
                    submits: Vec::new(),
                }
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::TextBox)
                        .key(1)
                        .value(self.value.clone())
                        .action(9),
                )
            }

            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                match event.kind {
                    EventKind::Change => {
                        if let EventPayload::Text(text) = event.payload {
                            self.value = text;
                        }
                    }
                    EventKind::Submit => {
                        if let EventPayload::Text(text) = event.payload {
                            self.submits.push(text);
                        }
                    }
                    _ => {}
                }
                Effects::none()
            }
        }

        let context = context(20, 4);
        let mut app = FieldApp::init(&context);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));

        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Char('a')))
            .unwrap();
        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Char('b')))
            .unwrap();
        assert_eq!(app.value, "ab");
        let upper = KeyChord::new(KeyCode::Char('C')).with_modifiers(Modifiers {
            shift: true,
            ..Modifiers::NONE
        });
        host.dispatch_key(&mut app, upper).unwrap();
        assert_eq!(app.value, "abC");

        let events = host.key(KeyChord::new(KeyCode::Left));
        assert!(events.is_empty(), "caret movement is host-owned");
        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Backspace))
            .unwrap();
        assert_eq!(app.value, "aC");

        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Space))
            .unwrap();
        assert_eq!(app.value, "a C");
        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Enter))
            .unwrap();
        assert_eq!(app.submits, vec!["a C".to_owned()]);
    }

    #[test]
    fn selection_extends_copies_and_ist_replaced_by_typing() {
        struct FieldApp {
            value: String,
        }

        impl App for FieldApp {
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
                        .action(9),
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

        let mut context = context(20, 4);
        context.host_features.clipboard = true;
        let mut app = FieldApp::init(&context);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));

        let shift = Modifiers {
            shift: true,
            ..Modifiers::NONE
        };
        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Home))
            .unwrap();
        for _ in 0..2 {
            host.dispatch_key(
                &mut app,
                KeyChord::new(KeyCode::Right).with_modifiers(shift),
            )
            .unwrap();
        }
        assert_eq!(host.selection(), Some((0, 2)));

        let ctrl_c = KeyChord::new(KeyCode::Char('c')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        host.dispatch_key(&mut app, ctrl_c).unwrap();
        assert_eq!(host.take_clipboard().as_deref(), Some("he"));

        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Char('x')))
            .unwrap();
        assert_eq!(app.value, "xllo", "typing replaces the selection");
        assert_eq!(host.selection(), None);

        let ctrl_a = KeyChord::new(KeyCode::Char('a')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        host.dispatch_key(&mut app, ctrl_a).unwrap();
        assert_eq!(host.selection(), Some((0, 4)));
        host.dispatch_key(&mut app, ctrl_c).unwrap();
        assert_eq!(host.take_clipboard().as_deref(), Some("xllo"));
    }

    #[test]
    fn paste_replaces_the_selection_and_cut_copies_it() {
        struct FieldApp {
            value: String,
        }

        impl App for FieldApp {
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
                        .action(9),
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

        let mut context = context(20, 4);
        context.host_features.clipboard = true;
        let mut app = FieldApp::init(&context);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));

        let ctrl = |ch: char| {
            KeyChord::new(KeyCode::Char(ch)).with_modifiers(Modifiers {
                ctrl: true,
                ..Modifiers::NONE
            })
        };
        host.dispatch_key(&mut app, ctrl('a')).unwrap();
        for event in host.paste("a\nb") {
            host.dispatch(&mut app, event).unwrap();
        }
        assert_eq!(app.value, "a b", "line breaks become spaces");

        host.dispatch_key(&mut app, ctrl('a')).unwrap();
        host.dispatch_key(&mut app, ctrl('x')).unwrap();
        assert_eq!(app.value, "");
        assert_eq!(host.take_clipboard().as_deref(), Some("a b"));
    }

    #[test]
    fn a_wide_row_scrolls_horizontally() {
        struct WideApp;

        impl App for WideApp {
            fn init(_context: &Context) -> Self {
                Self
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(
                    Element::new(Kind::Table).label("wide").child(
                        Element::new(Kind::Row).child(
                            Element::new(Kind::Text)
                                .role(Role::Cell)
                                .text("x".repeat(200)),
                        ),
                    ),
                )
            }

            fn update(&mut self, _event: Event, _context: &Context) -> Effects {
                Effects::none()
            }
        }

        let context = context(20, 6);
        let mut app = WideApp;
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        let table = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.kind == Kind::Table)
            .unwrap()
            .id;
        let rect = host.snapped().unwrap().rects[table.index()];
        let x = rect.x as f32 + rect.width as f32 / 2.0;
        let y = rect.y as f32 + rect.height as f32 / 2.0;

        let _ = host.wheel_h(x, y, 1);
        assert!(
            host.trace().iter().any(|command| matches!(
                command,
                Command::Scroll { x, .. } if *x > 0.0
            )),
            "trace: {:?}",
            host.trace()
        );
    }

    #[test]
    fn a_call_runs_through_the_broker_and_returns_a_result_event() {
        struct CallApp {
            value: String,
        }

        impl App for CallApp {
            fn init(_context: &Context) -> Self {
                Self {
                    value: "waiting".to_owned(),
                }
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(Element::new(Kind::Text).text(self.value.clone()))
            }

            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                match event.kind {
                    EventKind::Activate => {
                        Effects::none().with(Effect::call(7, "demo.echo", b"payload".to_vec()))
                    }
                    EventKind::Result => {
                        if let EventPayload::Result(Outcome::Ok(payload)) = event.payload {
                            self.value = String::from_utf8_lossy(&payload).into_owned();
                        }
                        Effects::none()
                    }
                    _ => Effects::none(),
                }
            }
        }

        struct Echo;
        impl Broker for Echo {
            fn call(&self, request: &CallRequest) -> Outcome {
                Outcome::Ok(request.params.clone())
            }
        }

        let context = context(20, 4);
        let mut app = CallApp::init(&context);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();

        host.dispatch_with(&mut app, Event::activate(NodeId(0)), &Echo)
            .unwrap();
        assert!(host.screen().text().contains("payload"));
        assert_eq!(app.value, "payload");
        assert_eq!(host.effects().len(), 0);
    }

    #[test]
    fn mount_with_executes_calls_from_the_first_update() {
        struct StartCall {
            value: String,
        }

        impl App for StartCall {
            fn init(_context: &Context) -> Self {
                Self {
                    value: "waiting".to_owned(),
                }
            }

            fn start_update(&mut self, context: &Context) -> Update {
                let tree = self.view(context).build();
                Update::new(
                    tree,
                    Effects::none().with(Effect::call(3, "demo.start", b"hello".to_vec())),
                )
            }

            fn view(&self, _context: &Context) -> Element {
                Element::new(Kind::Column).child(Element::new(Kind::Text).text(self.value.clone()))
            }

            fn update(&mut self, event: Event, _context: &Context) -> Effects {
                if let EventKind::Result = event.kind
                    && let EventPayload::Result(Outcome::Ok(payload)) = event.payload
                {
                    self.value = String::from_utf8_lossy(&payload).into_owned();
                }
                Effects::none()
            }
        }

        struct Echo;
        impl Broker for Echo {
            fn call(&self, request: &CallRequest) -> Outcome {
                Outcome::Ok(request.params.clone())
            }
        }

        let context = context(20, 4);
        let mut app = StartCall::init(&context);
        let mut host = TuiHost::new(context).unwrap();
        host.mount_with(&mut app, &Echo).unwrap();
        assert_eq!(app.value, "hello");
        assert!(host.screen().text().contains("hello"));
    }

    #[test]
    fn the_wheel_scrolls_the_table_under_the_pointer() {
        let rows = (0..20).map(|index| {
            Element::new(Kind::Row).key(index + 10).child(
                Element::new(Kind::Text)
                    .role(Role::Cell)
                    .text(format!("row {index}")),
            )
        });
        let element = Element::new(Kind::Column).child(
            Element::new(Kind::Table)
                .key(1)
                .grow(1.0)
                .min_height(0.0)
                .children(rows),
        );
        let context = context(20, 6);
        let mut app = TreeApp::new(element);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert!(host.screen().text().contains("row 0"));
        assert!(!host.screen().text().contains("row 19"));

        let table = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.key == Some(1))
            .map(|node| node.id)
            .unwrap();
        let (x, y) = center(&host, table);
        host.wheel(x, y, 2);
        assert!(
            host.trace()
                .iter()
                .any(|command| matches!(command, Command::Scroll { .. }))
        );
        let text = host.screen().text();
        assert!(text.contains("row 6"), "{text}");
        assert!(!text.contains("row 0"), "{text}");
    }

    #[test]
    fn trace_matches_headless_for_the_same_app() {
        let tui_context = context(80, 24);
        let mut headless_context = Context::new(Platform::Headless, Size::new(640.0, 384.0));
        headless_context.theme = tui_context.theme;
        headless_context.color = tui_context.color;
        let mut tui_app = DemoApp::init(&tui_context);
        let mut headless_app = DemoApp::init(&headless_context);
        let mut tui = TuiHost::new(tui_context).unwrap();
        let mut headless = HeadlessHost::new(headless_context);

        tui.mount(&mut tui_app).unwrap();
        headless.mount(&mut headless_app).unwrap();
        assert_eq!(tui.trace(), headless.trace());

        let event = Event::activate(NodeId(3)).with_action(ACTION_REFRESH);
        tui.dispatch(&mut tui_app, event.clone()).unwrap();
        headless.dispatch(&mut headless_app, event).unwrap();
        assert_eq!(tui.trace(), headless.trace());
    }

    #[test]
    fn a_focused_row_scrolls_into_view_and_pages() {
        let rows = (0..20).map(|index| {
            Element::new(Kind::Row).key(index).focusable(true).child(
                Element::new(Kind::Text)
                    .role(Role::Cell)
                    .text(format!("row {index}")),
            )
        });
        let element = Element::new(Kind::Column).child(
            Element::new(Kind::Table)
                .grow(1.0)
                .min_height(0.0)
                .children(rows),
        );
        let context = context(20, 6);
        let mut app = TreeApp::new(element);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert!(host.screen().text().contains("row 0"));
        assert!(!host.screen().text().contains("row 19"));

        let last = host
            .tree()
            .unwrap()
            .nodes
            .iter()
            .find(|node| node.key == Some(19))
            .map(|node| node.id)
            .unwrap();
        host.focus_node(last);
        assert!(host.screen().text().contains("row 19"));
        assert!(
            host.trace()
                .iter()
                .any(|command| matches!(command, Command::Scroll { .. }))
        );

        let events = host.key(KeyChord::new(KeyCode::PageUp));
        assert!(events.is_empty());
        assert!(!host.screen().text().contains("row 19"));
        assert!(host.screen().text().contains("row 14"));

        let _ = host.key(KeyChord::new(KeyCode::Home));
        assert!(host.screen().text().contains("row 0"));
        let _ = host.key(KeyChord::new(KeyCode::End));
        assert!(host.screen().text().contains("row 19"));
    }

    #[test]
    fn a_scroll_to_effect_reveals_the_target() {
        let rows = (0..20).map(|index| {
            Element::new(Kind::Row).key(index).child(
                Element::new(Kind::Text)
                    .role(Role::Cell)
                    .text(format!("row {index}")),
            )
        });
        let element = Element::new(Kind::Column).child(
            Element::new(Kind::Table)
                .grow(1.0)
                .min_height(0.0)
                .children(rows),
        );
        let context = context(20, 6);
        let mut app = TreeApp::new(element);
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();

        let tree = host.tree().unwrap().clone();
        let last = tree
            .nodes
            .iter()
            .find(|node| node.key == Some(19))
            .map(|node| node.id)
            .unwrap();
        host.apply(Update::new(
            tree,
            Effects::none().with(Effect::scroll_to(last, ScrollAlign::End)),
        ))
        .unwrap();
        assert!(host.screen().text().contains("row 19"));
        assert!(
            host.trace()
                .iter()
                .any(|command| matches!(command, Command::Scroll { .. }))
        );
    }

    #[test]
    fn a_focus_move_emits_focus_and_paint() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        assert!(
            !host
                .trace()
                .iter()
                .any(|command| matches!(command, Command::Focus { .. }))
        );

        let _ = host.key(KeyChord::new(KeyCode::Tab));
        assert_eq!(host.focused(), Some(NodeId(1)));
        assert_eq!(host.trace().last(), Some(&Command::Paint));
        assert!(
            host.trace()
                .iter()
                .any(|command| matches!(command, Command::Focus { node: Some(1) }))
        );
        assert_eq!(
            host.trace()
                .iter()
                .filter(|command| matches!(command, Command::Bounds { .. }))
                .count(),
            host.tree().unwrap().len()
        );
        assert!(!host.trace().iter().any(|command| matches!(
            command,
            Command::Create { .. } | Command::Remove { .. } | Command::Update { .. }
        )));
    }

    #[test]
    fn resize_recomputes_the_frame_and_keeps_focus() {
        let context = context(40, 10);
        let mut app = TreeApp::new(buttons());
        let mut host = TuiHost::new(context).unwrap();
        host.mount(&mut app).unwrap();
        host.focus_node(NodeId(1));

        host.resize(Size::new(20.0 * 8.0, 5.0 * 16.0)).unwrap();
        assert_eq!(host.screen().width(), 20);
        assert_eq!(host.screen().height(), 5);
        assert_eq!(host.focused(), Some(NodeId(1)));
        assert_eq!(host.trace().last(), Some(&Command::Paint));
        assert!(
            host.trace()
                .iter()
                .any(|command| matches!(command, Command::Bounds { .. }))
        );
        assert!(
            !host
                .trace()
                .iter()
                .any(|command| matches!(command, Command::Focus { .. }))
        );
    }

    #[test]
    fn rejects_a_non_terminal_context() {
        let context = Context::new(Platform::Web, Size::new(800.0, 600.0));
        assert_eq!(TuiHost::new(context).unwrap_err(), TuiError::NotTui);
    }

    #[test]
    fn rejects_a_viewport_smaller_than_one_cell() {
        let context = context(0, 4);
        assert_eq!(TuiHost::new(context).unwrap_err(), TuiError::EmptyGrid);
    }
}
