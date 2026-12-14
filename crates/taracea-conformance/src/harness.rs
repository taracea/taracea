//! Deterministic replay and validation.

use taracea_core::prelude::*;

/// The first contract violation found while replaying a script.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HarnessError {
    /// A produced tree failed validation.
    Tree(ValidationError),
    /// A produced effect list failed validation.
    Effects(ValidationError),
}

impl std::fmt::Display for HarnessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
            Self::Effects(error) => write!(f, "invalid effects: {error}"),
        }
    }
}

impl std::error::Error for HarnessError {}

impl From<ValidationError> for HarnessError {
    fn from(error: ValidationError) -> Self {
        Self::Tree(error)
    }
}

/// Replays a scripted event sequence and validates every update.
///
/// # Errors
///
/// Returns the first invalid tree or effect list.
pub fn run_script<A: App>(
    app: &mut A,
    context: &Context,
    events: impl IntoIterator<Item = Event>,
) -> Result<Vec<Update>, HarnessError> {
    run_script_with_limits(app, context, events, &Limits::default())
}

/// Replays a script with custom limits.
///
/// # Errors
///
/// Returns the first invalid tree or effect list.
pub fn run_script_with_limits<A: App>(
    app: &mut A,
    context: &Context,
    events: impl IntoIterator<Item = Event>,
    limits: &Limits,
) -> Result<Vec<Update>, HarnessError> {
    let mut updates = Vec::new();
    for event in events {
        let update = app.update_to_tree(event, context);
        update
            .tree
            .validate_with(limits)
            .map_err(HarnessError::Tree)?;
        update
            .effects
            .validate_with(limits)
            .map_err(HarnessError::Effects)?;
        updates.push(update);
    }
    Ok(updates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{ACTION_FILTER, ACTION_REFRESH, DemoApp};

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    #[test]
    fn replays_and_validates() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let events = vec![
            Event::change(NodeId(2), "a").with_action(ACTION_FILTER),
            Event::activate(NodeId(3)).with_action(ACTION_REFRESH),
        ];
        let updates = run_script(&mut app, &context, events).unwrap();
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[1].effects.len(), 1);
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
        let error = run_script(&mut app, &context, [Event::context()]).unwrap_err();
        assert!(matches!(error, HarnessError::Tree(_)));
    }
}

#[cfg(test)]
mod headless_tests {
    use super::*;
    use crate::app::{ACTION_REFRESH, DemoApp};
    use taracea_headless::{Command, HeadlessHost};

    #[test]
    fn demo_runs_through_the_headless_host() {
        let context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
        let mut app = DemoApp::init(&context);
        let mut host = HeadlessHost::new(context);

        let trace = host.mount(&mut app).unwrap().to_vec();
        assert_eq!(trace.last(), Some(&Command::Paint));
        assert!(trace.iter().any(|command| matches!(
            command,
            Command::Create {
                kind: Kind::Table,
                ..
            }
        )));
        let bounds = trace
            .iter()
            .filter(|command| matches!(command, Command::Bounds { .. }))
            .count();
        assert_eq!(bounds, host.tree().unwrap().len());
        assert!(
            trace
                .iter()
                .any(|command| matches!(command, Command::Text { .. }))
        );
        assert!(host.layout().is_some());

        let trace = host
            .dispatch(
                &mut app,
                Event::activate(NodeId(3)).with_action(ACTION_REFRESH),
            )
            .unwrap()
            .to_vec();
        let has_update = trace
            .iter()
            .any(|command| matches!(command, Command::Update { .. }));
        let ends_with_paint = trace.last() == Some(&Command::Paint);
        assert!(has_update);
        assert!(ends_with_paint);
        assert_eq!(host.effects().len(), 1);
        assert!(host.layout().is_some());
    }
}

#[cfg(all(test, feature = "wasm"))]
mod wasm_tests {
    use super::*;
    use crate::app::{ACTION_REFRESH, DemoApp};
    use taracea_headless::{Command, HeadlessHost};
    use taracea_wasm::WasmHost;

    #[test]
    fn the_demo_component_runs_through_the_headless_host() {
        let Ok(path) = std::env::var("TARACEA_DEMO_WASM") else {
            eprintln!("TARACEA_DEMO_WASM is not set; skipping the sandboxed demo");
            return;
        };
        let context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
        let companion = DemoApp::init(&context);

        let mut guest = WasmHost::from_file(path).unwrap();
        let mut host = HeadlessHost::new(context.clone());

        let event = Event::activate(NodeId(3)).with_action(ACTION_REFRESH);
        assert!(matches!(
            guest.dispatch(&context, &event),
            Err(taracea_wasm::WasmError::InvalidCall(_))
        ));

        let update = guest.init(&context).unwrap();
        assert!(matches!(
            guest.init(&context),
            Err(taracea_wasm::WasmError::InvalidCall(_))
        ));
        let trace = host.apply(update).unwrap().to_vec();
        assert_eq!(trace.last(), Some(&Command::Paint));
        assert!(trace.iter().any(|command| matches!(
            command,
            Command::Create {
                kind: Kind::Table,
                ..
            }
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

        // The sandboxed and native runs share the contract.
        assert_eq!(
            host.tree().unwrap().len(),
            companion.view(&context).build().len()
        );

        let event = Event::activate(NodeId(3)).with_action(ACTION_REFRESH);
        let trace = host
            .apply(guest.dispatch(&context, &event).unwrap())
            .unwrap()
            .to_vec();
        assert!(
            trace
                .iter()
                .any(|command| matches!(command, Command::Update { .. }))
        );
        assert_eq!(trace.last(), Some(&Command::Paint));
        assert_eq!(host.effects().len(), 1);
    }
}
