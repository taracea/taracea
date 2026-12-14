//! Drives a sandboxed wasm component as a host [`App`].
//!
//! [`WasmHost`] owns the instance and validates every update. This adapter makes
//! that instance usable by any host that accepts a `taracea_core::App`: the first
//! snapshot runs the guest's `init`, later snapshots run `dispatch`, and the
//! returned tree and effects cross the host boundary unchanged.

use std::path::Path;

use taracea_core::prelude::*;

use crate::{WasmError, WasmHost};

/// A sandboxed component presented as an app.
///
/// Construction is fallible because loading a component can fail. The host's
/// `App::init` cannot express that, so embedders build [`WasmApp`] with
/// [`WasmApp::from_file`] and pass it to a runner that takes an already created
/// app.
pub struct WasmApp {
    guest: Option<WasmHost>,
    started: bool,
    last: Option<Update>,
    error: Option<String>,
}

impl WasmApp {
    /// Wraps an already loaded guest. `init` runs on the first snapshot.
    #[must_use]
    pub fn new(guest: WasmHost) -> Self {
        Self {
            guest: Some(guest),
            started: false,
            last: None,
            error: None,
        }
    }

    /// Loads a component file and wraps it.
    ///
    /// # Errors
    ///
    /// Returns the loader error for an unreadable, malformed or incompatible
    /// component.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, WasmError> {
        Ok(Self::new(WasmHost::from_file(path)?))
    }

    /// The last failure, if the guest or its update was rejected.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The last accepted update.
    #[must_use]
    pub const fn last(&self) -> Option<&Update> {
        self.last.as_ref()
    }

    fn accept(&mut self, update: Update) -> Update {
        self.error = None;
        self.last = Some(update.clone());
        update
    }

    fn fail(&mut self, message: String) -> Update {
        self.error = Some(message.clone());
        let update = Update::new(error_element(&message).build(), Effects::none());
        self.last = Some(update.clone());
        update
    }

    fn start(&mut self, context: &Context) -> Update {
        if self.started {
            return self
                .last
                .clone()
                .unwrap_or_else(|| self.fail("the component was already started".to_owned()));
        }
        let Some(guest) = self.guest.as_mut() else {
            return self.fail("no wasm component was loaded".to_owned());
        };
        match guest.init(context) {
            Ok(update) => {
                self.started = true;
                self.accept(update)
            }
            Err(error) => self.fail(error.to_string()),
        }
    }
}

impl App for WasmApp {
    fn init(_context: &Context) -> Self {
        // `App::init` cannot fail. Embedders use `WasmApp::from_file` so the
        // component error is reported before the terminal or window is opened.
        Self {
            guest: None,
            started: false,
            last: None,
            error: Some("load a wasm component before running the app".to_owned()),
        }
    }

    fn start_update(&mut self, context: &Context) -> Update {
        self.start(context)
    }

    fn view(&self, _context: &Context) -> Element {
        match self.last.as_ref() {
            Some(update) => Element::from_tree(&update.tree),
            None => error_element("the wasm component has not started"),
        }
    }

    fn update(&mut self, _event: Event, _context: &Context) -> Effects {
        Effects::none()
    }

    fn update_to_tree(&mut self, event: Event, context: &Context) -> Update {
        if !self.started {
            return self.start(context);
        }
        let Some(guest) = self.guest.as_mut() else {
            return self.fail("no wasm component was loaded".to_owned());
        };
        match guest.dispatch(context, &event) {
            Ok(update) => self.accept(update),
            Err(error) => self.fail(error.to_string()),
        }
    }
}

fn error_element(message: &str) -> Element {
    Element::new(Kind::Column)
        .padding(Thickness::uniform(4.0))
        .gap(2.0)
        .child(Element::new(Kind::Heading).text("Sandboxed app error"))
        .child(
            Element::new(Kind::Text)
                .role(Role::Status)
                .text(message.to_owned()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_component_renders_an_explicit_error() {
        let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
        let mut app = WasmApp::init(&context);
        let update = app.start_update(&context);
        assert_eq!(update.tree.validate(), Ok(()));
        assert_eq!(app.error(), Some("no wasm component was loaded"));
        assert!(update.tree.nodes.iter().any(|node| {
            node.role == Role::Status
                && node.props.text.as_deref() == Some("no wasm component was loaded")
        }));
    }
}
