//! The Phase 1 demo component.
//!
//! It wires the deterministic [`DemoApp`] to the typed `taracea:app/guest@1`
//! world. The host calls `init` once and `dispatch` for each event.

use std::cell::RefCell;

use taracea_abi::{Guest, bindings, convert, types};
use taracea_conformance::DemoApp;
use taracea_core::prelude::*;

thread_local! {
    static APP: RefCell<Option<DemoApp>> = const { RefCell::new(None) };
}

struct Component;

impl Guest for Component {
    fn init(context: types::Context) -> Result<types::Update, String> {
        let context = convert::context_from_wit(context);
        let app = DemoApp::init(&context);
        let update = Update::new(app.view(&context).build(), Effects::none());
        validate(&update)?;
        APP.with(|slot| *slot.borrow_mut() = Some(app));
        Ok(convert::update_to_wit(&update))
    }

    fn dispatch(context: types::Context, event: types::Event) -> Result<types::Update, String> {
        let context = convert::context_from_wit(context);
        let event = convert::event_from_wit(event);
        APP.with(|slot| {
            let mut slot = slot.borrow_mut();
            let app = slot.as_mut().ok_or("dispatch before init")?;
            let update = app.update_to_tree(event, &context);
            validate(&update)?;
            Ok(convert::update_to_wit(&update))
        })
    }
}

fn validate(update: &Update) -> Result<(), String> {
    update.tree.validate().map_err(|error| error.to_string())?;
    update
        .effects
        .validate()
        .map_err(|error| error.to_string())?;
    Ok(())
}

bindings::export!(Component);

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_conformance::app::ACTION_REFRESH;

    #[test]
    fn init_and_dispatch_round_trip() {
        let core_context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
        let wit_context = convert::context_to_wit(&core_context);

        let first = convert::update_from_wit(Component::init(wit_context).unwrap());
        assert_eq!(first.tree.validate(), Ok(()));

        let event = Event::activate(NodeId(3)).with_action(ACTION_REFRESH);
        let wit_event = convert::event_to_wit(&event);
        let next = convert::update_from_wit(Component::dispatch(wit_context, wit_event).unwrap());
        assert_eq!(next.tree.validate(), Ok(()));
        assert_eq!(next.effects.len(), 1);
    }
}
