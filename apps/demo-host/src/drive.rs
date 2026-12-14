//! Executes an update's `call` effects for the sandboxed demo.

use std::fmt;

use taracea_core::prelude::*;
use taracea_host_core::Broker;
use taracea_wasm::{WasmError, WasmHost};

/// Why driving a sandboxed app failed.
#[derive(Debug)]
pub enum DriveError {
    /// The guest failed.
    Wasm(WasmError),
    /// Calls kept producing calls past the synchronous budget.
    EffectLoop,
}

impl fmt::Display for DriveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wasm(error) => write!(f, "{error}"),
            Self::EffectLoop => f.write_str("effects kept producing calls"),
        }
    }
}

impl std::error::Error for DriveError {}

impl From<WasmError> for DriveError {
    fn from(error: WasmError) -> Self {
        Self::Wasm(error)
    }
}

/// Executes every `call` in `update`, delivering each outcome to the guest.
///
/// Returns the update that has no pending calls. Other effects are left to the
/// embedder; this reference loop only wires the call seam.
///
/// # Errors
///
/// Returns a guest error or an effect loop that exceeds the budget.
pub fn drive_wasm<B: Broker>(
    guest: &mut WasmHost,
    context: &Context,
    mut update: Update,
    broker: &B,
) -> Result<Update, DriveError> {
    for _ in 0..32 {
        let calls: Vec<CallRequest> = (&update.effects)
            .into_iter()
            .filter_map(|effect| match effect {
                Effect::Call(request) => Some(request.clone()),
                _ => None,
            })
            .collect();
        if calls.is_empty() {
            return Ok(update);
        }
        for request in calls {
            let outcome = broker.call(&request);
            update = guest.dispatch(context, &Event::result(request.request, outcome))?;
        }
    }
    Err(DriveError::EffectLoop)
}
