//! The app contract.

use crate::context::Context;
use crate::effect::Effects;
use crate::element::Element;
use crate::event::Event;
use crate::tree::Tree;

/// The result of one update: the next tree and the effects to execute.
#[derive(Clone, PartialEq, Debug)]
pub struct Update {
    /// The tree to render.
    pub tree: Tree,
    /// Effects for the host.
    pub effects: Effects,
}

impl Update {
    /// Creates an update.
    #[must_use]
    pub const fn new(tree: Tree, effects: Effects) -> Self {
        Self { tree, effects }
    }
}

/// A Taracea application.
///
/// State lives in the app. The host owns the instance, the event loop and the
/// effects; it never inspects the state.
pub trait App: Sized {
    /// Creates the initial state.
    fn init(context: &Context) -> Self;

    /// Returns the first update for a freshly constructed app.
    ///
    /// Hosts call this once before delivering events. The default projects the
    /// initial state with no effects; apps that must start work immediately,
    /// such as a sandboxed guest running its `init`, override it.
    fn start_update(&mut self, context: &Context) -> Update {
        Update::new(self.view(context).build(), Effects::none())
    }

    /// Projects the current state into an element.
    fn view(&self, context: &Context) -> Element;

    /// Advances state in response to an event.
    fn update(&mut self, event: Event, context: &Context) -> Effects;

    /// Applies an event and returns the next tree plus its effects.
    fn update_to_tree(&mut self, event: Event, context: &Context) -> Update {
        let effects = self.update(event, context);
        let tree = self.view(context).build();
        Update::new(tree, effects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::Platform;
    use crate::context::Size;
    use crate::event::EventKind;
    use crate::props::Thickness;
    use crate::tree::Kind;

    struct Counter {
        count: u32,
    }

    impl App for Counter {
        fn init(_context: &Context) -> Self {
            Self { count: 0 }
        }

        fn view(&self, _context: &Context) -> Element {
            Element::new(Kind::Column)
                .padding(Thickness::uniform(2.0))
                .child(Element::new(Kind::Text).text(self.count.to_string()))
        }

        fn update(&mut self, event: Event, _context: &Context) -> Effects {
            if event.kind == EventKind::Activate {
                self.count += 1;
            }
            Effects::none()
        }
    }

    #[test]
    fn update_builds_the_next_tree() {
        let context = Context::new(Platform::Headless, Size::new(80.0, 24.0));
        let mut app = Counter::init(&context);
        let update = app.update_to_tree(Event::activate(crate::ids::NodeId(1)), &context);
        assert_eq!(update.tree.nodes[1].props.text.as_deref(), Some("1"));
        assert!(update.effects.is_empty());
    }
}
