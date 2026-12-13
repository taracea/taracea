//! The app contract and its environment.
//!
//! An app is a state machine: [`App::view`] projects state into an [`Element`],
//! and [`App::update`] advances state in response to an [`Event`], returning
//! [`Effects`] for the host to execute.

use crate::effect::Effects;
use crate::event::Event;
use crate::tree::{Element, Tree};

/// The medium the app is running in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// A browser document.
    Web,
    /// A native window.
    Desktop,
    /// A terminal.
    Tui,
}

impl Platform {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Desktop => "desktop",
            Self::Tui => "tui",
        }
    }
}

/// The theme a host resolved from its environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Light surfaces.
    Light,
    /// Dark surfaces.
    Dark,
    /// Terminal palette.
    Terminal,
}

impl Theme {
    /// Lowercase, stable name used by hosts and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Terminal => "terminal",
        }
    }
}

/// What the current host can do.
///
/// The app adapts with these flags. A capability is a promise: a host that sets
/// it must implement it, or fail its conformance suite.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// Pointer hover transitions.
    pub hover: bool,
    /// Pointer movement.
    pub pointer: bool,
    /// Images and media.
    pub images: bool,
    /// Interpolated animation.
    pub animation: bool,
    /// System clipboard.
    pub clipboard: bool,
    /// Host-owned dialogs.
    pub dialogs: bool,
}

impl Capabilities {
    /// The baseline capabilities of a platform.
    #[must_use]
    pub const fn for_platform(platform: Platform) -> Self {
        match platform {
            Platform::Web => Self {
                hover: true,
                pointer: true,
                images: true,
                animation: true,
                clipboard: true,
                dialogs: true,
            },
            Platform::Desktop => Self {
                hover: true,
                pointer: true,
                images: true,
                animation: true,
                clipboard: true,
                dialogs: true,
            },
            Platform::Tui => Self {
                hover: false,
                pointer: false,
                images: false,
                animation: false,
                clipboard: true,
                dialogs: false,
            },
        }
    }
}

/// The environment a host gives an app when it starts and on every update.
#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    /// The medium.
    pub platform: Platform,
    /// Viewport width in logical units.
    pub width: u32,
    /// Viewport height in logical units.
    pub height: u32,
    /// Logical-to-physical scale. `1.0` in a terminal.
    pub scale: f32,
    /// Resolved theme.
    pub theme: Theme,
    /// Host capabilities.
    pub capabilities: Capabilities,
}

impl Context {
    /// Creates a context with the platform's default theme and capabilities.
    #[must_use]
    pub fn new(platform: Platform, width: u32, height: u32) -> Self {
        let theme = match platform {
            Platform::Tui => Theme::Terminal,
            Platform::Web | Platform::Desktop => Theme::Dark,
        };
        Self {
            platform,
            width,
            height,
            scale: 1.0,
            theme,
            capabilities: Capabilities::for_platform(platform),
        }
    }

    /// Whether the host is a terminal.
    #[must_use]
    pub const fn is_tui(&self) -> bool {
        matches!(self.platform, Platform::Tui)
    }
}

/// The result of one update: the next tree and the effects to execute.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    /// The tree to render.
    pub tree: Tree,
    /// Effects for the host.
    pub effects: Vec<crate::effect::Effect>,
}

/// A Taracea application.
///
/// State lives in the app. The host owns the instance, the event loop and the
/// effects; it never inspects the state.
pub trait App {
    /// Creates the initial state.
    fn init(ctx: &Context) -> Self
    where
        Self: Sized;

    /// Projects the current state into an element.
    fn view(&self, ctx: &Context) -> Element;

    /// Advances state in response to an event.
    fn update(&mut self, event: Event, ctx: &Context) -> Effects;

    /// Applies an event and returns the tree to render plus its effects.
    fn update_to_tree(&mut self, event: Event, ctx: &Context) -> Update {
        let effects = self.update(event, ctx);
        Update {
            tree: self.view(ctx).build(),
            effects: effects.into_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::Effect;
    use crate::event::EventKind;
    use crate::tree::{Column, NodeId, Text};

    struct Counter {
        count: u32,
    }

    impl App for Counter {
        fn init(_ctx: &Context) -> Self {
            Self { count: 0 }
        }

        fn view(&self, _ctx: &Context) -> Element {
            Column::new().child(Text::new(self.count.to_string()))
        }

        fn update(&mut self, event: Event, _ctx: &Context) -> Effects {
            if event.kind == EventKind::Press {
                self.count += 1;
            }
            Effects::none()
        }
    }

    #[test]
    fn tui_context_uses_terminal_theme() {
        let ctx = Context::new(Platform::Tui, 80, 24);
        assert_eq!(ctx.theme, Theme::Terminal);
        assert!(ctx.is_tui());
        assert!(!ctx.capabilities.hover);
    }

    #[test]
    fn web_context_has_pointer_capabilities() {
        let ctx = Context::new(Platform::Web, 1280, 720);
        assert_eq!(ctx.theme, Theme::Dark);
        assert!(ctx.capabilities.hover);
        assert!(ctx.capabilities.pointer);
    }

    #[test]
    fn update_projects_state_into_a_tree() {
        let ctx = Context::new(Platform::Tui, 80, 24);
        let mut app = Counter::init(&ctx);
        let update = app.update_to_tree(Event::press(NodeId(0)), &ctx);
        assert_eq!(update.tree.len(), 2);
        assert_eq!(
            update.tree.node(NodeId(1)).unwrap().props.text.as_deref(),
            Some("1")
        );
        assert!(update.effects.is_empty());
    }

    #[test]
    fn effects_survive_the_update() {
        struct Echo;
        impl App for Echo {
            fn init(_ctx: &Context) -> Self {
                Self
            }
            fn view(&self, _ctx: &Context) -> Element {
                Column::new()
            }
            fn update(&mut self, _event: Event, _ctx: &Context) -> Effects {
                Effects::from(vec![Effect::Notify {
                    text: "hi".to_owned(),
                }])
            }
        }

        let ctx = Context::new(Platform::Web, 10, 10);
        let mut app = Echo;
        let update = app.update_to_tree(Event::key("ctrl+r"), &ctx);
        assert_eq!(update.effects.len(), 1);
    }
}
