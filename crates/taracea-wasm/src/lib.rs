//! Loads and drives a sandboxed Taracea app component with wasmtime.
//!
//! The loader validates the component type before instantiating it: the app must
//! import `taracea:app/types@1.0.0` and export `init` and `dispatch`. Every
//! returned update is validated against the V1 limits; a guest error or an
//! invalid update never reaches a renderer.
//!
//! This is the sandboxed half of ADR 0003 (`docs/adr/0003-app-artifact.md`).
//! The embedded mode calls the same Rust crate directly.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

use std::fmt;
use std::path::Path;

use taracea_core::prelude::*;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, Linker};
use wasmtime::{Engine, Store};

/// Host bindings generated from the canonical WIT.
#[allow(missing_docs)] // generated bindings are documented by the WIT file
pub mod bindings {
    wasmtime::component::bindgen!({
        path: "wit/taracea-app.wit",
        world: "guest",
    });
}

mod app;
mod convert;

use bindings::Guest as AppWorld;

pub use app::WasmApp;

/// The concrete WIT package a Taracea app imports.
pub const ABI_PACKAGE: &str = "taracea:app@1.0.0";

/// The concrete interface a Taracea app imports.
pub const TYPES_INTERFACE: &str = "taracea:app/types@1.0.0";

/// A loader or guest failure.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WasmError {
    /// The artifact could not be read.
    Io(String),
    /// The bytes are not a wasm component.
    Decode(String),
    /// The component imports an interface the UI host does not provide.
    UnsupportedImport(String),
    /// The component does not import `taracea:app/types@1.0.0`.
    MissingInterface(String),
    /// The component does not export `init` or `dispatch`.
    MissingExport(String),
    /// The component type is not the expected one.
    InvalidComponent(String),
    /// Instantiation failed.
    Instantiate(String),
    /// The guest returned an error.
    Guest {
        /// The exported call that failed.
        call: &'static str,
        /// The guest's message.
        message: String,
    },
    /// The guest returned a tree or effects that violate the contract.
    InvalidUpdate(String),
    /// The host called `init`/`dispatch` in the wrong order.
    InvalidCall(&'static str),
}

impl fmt::Display for WasmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(f, "wasm artifact: {message}"),
            Self::Decode(message) => write!(f, "wasm component: {message}"),
            Self::UnsupportedImport(name) => {
                write!(f, "unsupported component import: {name}")
            }
            Self::MissingInterface(name) => {
                write!(f, "missing component import: {name}")
            }
            Self::MissingExport(name) => write!(f, "missing component export: {name}"),
            Self::InvalidComponent(message) => write!(f, "invalid component type: {message}"),
            Self::Instantiate(message) => write!(f, "instantiation failed: {message}"),
            Self::Guest { call, message } => write!(f, "{call} failed: {message}"),
            Self::InvalidUpdate(message) => write!(f, "invalid update: {message}"),
            Self::InvalidCall(message) => write!(f, "invalid call: {message}"),
        }
    }
}

impl std::error::Error for WasmError {}

/// A sandboxed app component instantiated in wasmtime.
pub struct WasmHost {
    store: Store<()>,
    app: AppWorld,
    limits: Limits,
    started: bool,
}

impl WasmHost {
    /// Loads a component from a file with the V1 limits.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be read, the component type does
    /// not implement `taracea:app/types@1.0.0` plus `init`/`dispatch`, or
    /// instantiation fails.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, WasmError> {
        let bytes = std::fs::read(path).map_err(|error| WasmError::Io(error.to_string()))?;
        Self::from_bytes(&bytes)
    }

    /// Loads a component from memory with the V1 limits.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed component, an unsupported import, a
    /// missing export or a failed instantiation.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, WasmError> {
        Self::with_limits(bytes, Limits::default())
    }

    /// Loads a component from memory with custom limits.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed component, an unsupported import, a
    /// missing export or a failed instantiation.
    pub fn with_limits(bytes: &[u8], limits: Limits) -> Result<Self, WasmError> {
        let engine = Engine::default();
        let component = Component::from_binary(&engine, bytes)
            .map_err(|error| WasmError::Decode(error.to_string()))?;
        validate_component(&engine, &component)?;

        let mut store = Store::new(&engine, ());
        let linker = Linker::new(&engine);
        let app = AppWorld::instantiate(&mut store, &component, &linker)
            .map_err(|error| WasmError::Instantiate(error.to_string()))?;

        Ok(Self {
            store,
            app,
            limits,
            started: false,
        })
    }

    /// The limits applied to every returned update.
    #[must_use]
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Starts the app and returns its first update.
    ///
    /// # Errors
    ///
    /// Returns a guest error or an update that violates the contract.
    pub fn init(&mut self, context: &Context) -> Result<Update, WasmError> {
        if self.started {
            return Err(WasmError::InvalidCall("init was already called"));
        }
        let wit = convert::context_to_wit(context);
        let update = self
            .app
            .call_init(&mut self.store, wit)
            .map_err(|error| WasmError::Instantiate(error.to_string()))?
            .map_err(|message| WasmError::Guest {
                call: "init",
                message,
            })?;
        let update = self.accept(update)?;
        self.started = true;
        Ok(update)
    }

    /// Delivers one normalized event and returns the next update.
    ///
    /// # Errors
    ///
    /// Returns a guest error or an update that violates the contract.
    pub fn dispatch(&mut self, context: &Context, event: &Event) -> Result<Update, WasmError> {
        if !self.started {
            return Err(WasmError::InvalidCall("dispatch was called before init"));
        }
        let wit_context = convert::context_to_wit(context);
        let wit_event = convert::event_to_wit(event);
        let update = self
            .app
            .call_dispatch(&mut self.store, wit_context, &wit_event)
            .map_err(|error| WasmError::Instantiate(error.to_string()))?
            .map_err(|message| WasmError::Guest {
                call: "dispatch",
                message,
            })?;
        self.accept(update)
    }

    fn accept(&self, update: bindings::taracea::app::types::Update) -> Result<Update, WasmError> {
        let update = convert::update_from_wit(update);
        update
            .tree
            .validate_with(&self.limits)
            .map_err(|error| WasmError::InvalidUpdate(error.to_string()))?;
        update
            .effects
            .validate_with(&self.limits)
            .map_err(|error| WasmError::InvalidUpdate(error.to_string()))?;
        Ok(update)
    }
}

impl fmt::Debug for WasmHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WasmHost")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

fn validate_component(engine: &Engine, component: &Component) -> Result<(), WasmError> {
    let ty = component.component_type();
    let mut has_types = false;
    for (name, item) in ty.imports(engine) {
        if name == TYPES_INTERFACE {
            if !matches!(item, ComponentItem::ComponentInstance(_)) {
                return Err(WasmError::InvalidComponent(format!(
                    "{name} is not an instance"
                )));
            }
            has_types = true;
        } else {
            return Err(WasmError::UnsupportedImport(name.to_owned()));
        }
    }
    if !has_types {
        return Err(WasmError::MissingInterface(TYPES_INTERFACE.to_owned()));
    }

    for export in ["init", "dispatch"] {
        match ty.get_export(engine, export) {
            Some(ComponentItem::ComponentFunc(_)) => {}
            _ => return Err(WasmError::MissingExport(export.to_owned())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_constants_are_concrete() {
        assert_eq!(ABI_PACKAGE, "taracea:app@1.0.0");
        assert_eq!(TYPES_INTERFACE, "taracea:app/types@1.0.0");
    }

    #[test]
    fn garbage_is_not_a_component() {
        let error = WasmHost::from_bytes(b"not wasm").unwrap_err();
        assert!(matches!(error, WasmError::Decode(_)));
    }

    #[test]
    fn a_missing_file_is_an_io_error() {
        let error = WasmHost::from_file("/tmp/taracea-does-not-exist.wasm").unwrap_err();
        assert!(matches!(error, WasmError::Io(_)));
    }
}
