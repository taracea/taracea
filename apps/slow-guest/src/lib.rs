//! A guest that never returns from `init`.
//!
//! It exists only to prove that a host execution timeout interrupts the guest,
//! reports an explicit resource error and unloads the instance. It has no UI.

use std::hint::black_box;

use taracea_abi::{Guest, bindings, types};

struct Component;

impl Guest for Component {
    fn init(_context: types::Context) -> Result<types::Update, String> {
        // The host must interrupt this loop with its epoch deadline or fuel.
        let mut counter: u64 = 1;
        loop {
            counter = black_box(counter.wrapping_add(1));
        }
    }

    fn dispatch(_context: types::Context, _event: types::Event) -> Result<types::Update, String> {
        Err("the slow guest never dispatches".to_owned())
    }
}

bindings::export!(Component);
