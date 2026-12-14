//! Runtime limits: a component that exhausts fuel or memory fails closed.
//!
//! The tests are gated by `TARACEA_DEMO_WASM`, which CI sets to the component it
//! builds from `apps/demo`. The unit-level behavior (classification, poisoning)
//! lives here; the tree and effect limits are covered by `taracea-conformance`.

use taracea_core::prelude::*;
use taracea_wasm::{Resources, WasmError, WasmHost};

fn component() -> Option<Vec<u8>> {
    let path = std::env::var("TARACEA_DEMO_WASM").ok()?;
    Some(std::fs::read(path).expect("read TARACEA_DEMO_WASM"))
}

fn context() -> Context {
    Context::new(Platform::Headless, Size::new(800.0, 600.0))
}

#[test]
fn the_default_resources_run_the_demo() {
    let Some(bytes) = component() else {
        eprintln!("TARACEA_DEMO_WASM is unset; skipping");
        return;
    };
    let mut host = WasmHost::from_bytes(&bytes).unwrap();
    assert!(!host.is_poisoned());
    let update = host.init(&context()).unwrap();
    assert_eq!(update.tree.validate(), Ok(()));
    let update = host.dispatch(&context(), &Event::context()).unwrap();
    assert_eq!(update.tree.validate(), Ok(()));
}

#[test]
fn out_of_fuel_is_explicit_and_unloads_the_instance() {
    let Some(bytes) = component() else {
        eprintln!("TARACEA_DEMO_WASM is unset; skipping");
        return;
    };
    let resources = Resources {
        fuel: Some(1_000),
        memory: None,
        timeout: None,
    };
    let mut host = WasmHost::with_resources(&bytes, Limits::default(), resources).unwrap();

    let error = host.init(&context()).unwrap_err();
    assert!(
        matches!(error, WasmError::Resource(_)),
        "expected a resource error, got {error}"
    );
    assert!(host.is_poisoned());
    assert!(host.unload_reason().is_some());

    // A poisoned instance never runs again, not even to report a stale frame.
    assert!(matches!(
        host.dispatch(&context(), &Event::context()),
        Err(WasmError::Unloaded)
    ));
}

#[test]
fn a_guest_that_never_returns_is_interrupted() {
    let Ok(path) = std::env::var("TARACEA_SLOW_WASM") else {
        eprintln!("TARACEA_SLOW_WASM is unset; skipping");
        return;
    };
    let bytes = std::fs::read(path).expect("read TARACEA_SLOW_WASM");
    let resources = Resources {
        fuel: None,
        memory: None,
        timeout: Some(std::time::Duration::from_millis(50)),
    };
    let mut host = WasmHost::with_resources(&bytes, Limits::default(), resources).unwrap();

    let started = std::time::Instant::now();
    let error = host.init(&context()).unwrap_err();
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "the deadline must stop the guest quickly"
    );
    assert!(
        matches!(error, WasmError::Resource(ref message) if message.contains("timed out")),
        "expected a timeout, got {error}"
    );
    assert!(host.is_poisoned());
    assert!(matches!(
        host.dispatch(&context(), &Event::context()),
        Err(WasmError::Unloaded)
    ));
}

#[test]
fn a_tiny_memory_budget_fails_closed() {
    let Some(bytes) = component() else {
        eprintln!("TARACEA_DEMO_WASM is unset; skipping");
        return;
    };
    let resources = Resources {
        fuel: None,
        memory: Some(64 * 1024),
        timeout: None,
    };
    match WasmHost::with_resources(&bytes, Limits::default(), resources) {
        Err(WasmError::Resource(message)) => {
            assert!(message.to_ascii_lowercase().contains("memory"), "{message}");
        }
        Err(error) => panic!("expected a memory limit error, got {error}"),
        Ok(mut host) => {
            let error = host.init(&context()).unwrap_err();
            assert!(
                matches!(error, WasmError::Resource(_)),
                "expected a resource error, got {error}"
            );
            assert!(host.is_poisoned());
        }
    }
}
