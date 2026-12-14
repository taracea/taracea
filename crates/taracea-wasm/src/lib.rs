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
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use taracea_core::prelude::*;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};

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
    /// The guest exhausted a runtime limit such as fuel or memory.
    Resource(String),
    /// The instance was unloaded after a fatal error.
    Unloaded,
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
            Self::Resource(message) => write!(f, "runtime limit: {message}"),
            Self::Unloaded => f.write_str("the guest instance is unloaded"),
        }
    }
}

impl std::error::Error for WasmError {}

/// Runtime resource limits for a sandboxed instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resources {
    /// Fuel budget reset before every `init`/`dispatch`; `None` disables fuel
    /// metering.
    pub fuel: Option<u64>,
    /// Maximum linear memory in bytes; `None` leaves it to the runtime.
    pub memory: Option<usize>,
    /// Wall-clock budget for one `init`/`dispatch`; `None` disables the epoch
    /// deadline.
    pub timeout: Option<Duration>,
}

impl Resources {
    /// The V1 sandbox: 50 million fuel per call, 256 MiB of memory and a 500 ms
    /// execution deadline.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            fuel: Some(50_000_000),
            memory: Some(256 * 1024 * 1024),
            timeout: Some(Duration::from_millis(500)),
        }
    }
}

impl Default for Resources {
    fn default() -> Self {
        Self::new()
    }
}

struct StoreData {
    limits: StoreLimits,
}

/// How often the epoch ticker wakes. The execution deadline is rounded up to a
/// whole number of ticks.
const EPOCH_TICK: Duration = Duration::from_millis(5);

/// Advances the engine epoch while the host lives, so an epoch deadline can
/// interrupt a guest that never yields.
struct EpochTicker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl EpochTicker {
    fn start(engine: Engine) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                thread::sleep(EPOCH_TICK);
                engine.increment_epoch();
            }
        });
        Self {
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for EpochTicker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// A sandboxed app component instantiated in wasmtime.
pub struct WasmHost {
    store: Option<Store<StoreData>>,
    app: Option<AppWorld>,
    limits: Limits,
    resources: Resources,
    started: bool,
    poisoned: Option<String>,
    _ticker: Option<EpochTicker>,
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
        Self::with_resources(bytes, limits, Resources::default())
    }

    /// Loads a component from memory with custom update limits and runtime
    /// resources.
    ///
    /// # Errors
    ///
    /// Returns an error for a malformed component, an unsupported import, a
    /// missing export, a failed instantiation or a memory budget the runtime
    /// refuses.
    pub fn with_resources(
        bytes: &[u8],
        limits: Limits,
        resources: Resources,
    ) -> Result<Self, WasmError> {
        let mut config = Config::new();
        if resources.fuel.is_some() {
            config.consume_fuel(true);
        }
        if resources.timeout.is_some() {
            config.epoch_interruption(true);
        }
        let engine = Engine::new(&config).map_err(|error| WasmError::Decode(error.to_string()))?;
        let component = Component::from_binary(&engine, bytes)
            .map_err(|error| WasmError::Decode(error.to_string()))?;
        validate_component(&engine, &component)?;

        let store_limits = match resources.memory {
            Some(bytes) => StoreLimitsBuilder::new().memory_size(bytes).build(),
            None => StoreLimits::default(),
        };
        let mut store = Store::new(
            &engine,
            StoreData {
                limits: store_limits,
            },
        );
        store.limiter(|data| &mut data.limits);
        // With epochs enabled the default deadline (0) traps immediately, so a
        // budget must be in place before instantiation too.
        set_deadline(&mut store, resources.timeout);
        if let Some(fuel) = resources.fuel {
            store
                .set_fuel(fuel)
                .map_err(|error| WasmError::Resource(error.to_string()))?;
        }
        let linker = Linker::new(&engine);
        let app =
            AppWorld::instantiate(&mut store, &component, &linker).map_err(classify_instantiate)?;

        Ok(Self {
            store: Some(store),
            app: Some(app),
            limits,
            resources,
            started: false,
            poisoned: None,
            _ticker: resources
                .timeout
                .map(|_| EpochTicker::start(engine.clone())),
        })
    }

    /// The limits applied to every returned update.
    #[must_use]
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The runtime resources configured for this instance.
    #[must_use]
    pub const fn resources(&self) -> Resources {
        self.resources
    }

    /// Whether a fatal error unloaded the instance.
    #[must_use]
    pub fn is_poisoned(&self) -> bool {
        self.poisoned.is_some()
    }

    /// The reason the instance was unloaded, if it was.
    #[must_use]
    pub fn unload_reason(&self) -> Option<&str> {
        self.poisoned.as_deref()
    }

    /// Starts the app and returns its first update.
    ///
    /// # Errors
    ///
    /// Returns a guest error, an exhausted resource or an update that violates
    /// the contract. Any of them unloads the instance.
    pub fn init(&mut self, context: &Context) -> Result<Update, WasmError> {
        if self.started {
            return Err(WasmError::InvalidCall("init was already called"));
        }
        self.check_loaded()?;
        self.reset_fuel()?;
        let wit = convert::context_to_wit(context);
        let outcome = {
            let (Some(store), Some(app)) = (self.store.as_mut(), self.app.as_ref()) else {
                return Err(WasmError::Unloaded);
            };
            app.call_init(store, wit)
        };
        let update = match outcome {
            Ok(Ok(update)) => update,
            Ok(Err(message)) => {
                self.poison(&message);
                return Err(WasmError::Guest {
                    call: "init",
                    message,
                });
            }
            Err(error) => return Err(self.fatal("init", error)),
        };
        let update = match self.accept(update) {
            Ok(update) => update,
            Err(error) => {
                self.poison(&error.to_string());
                return Err(error);
            }
        };
        self.started = true;
        Ok(update)
    }

    /// Delivers one normalized event and returns the next update.
    ///
    /// # Errors
    ///
    /// Returns a guest error, an exhausted resource or an update that violates
    /// the contract. Any of them unloads the instance.
    pub fn dispatch(&mut self, context: &Context, event: &Event) -> Result<Update, WasmError> {
        self.check_loaded()?;
        if !self.started {
            return Err(WasmError::InvalidCall("dispatch was called before init"));
        }
        self.reset_fuel()?;
        let wit_context = convert::context_to_wit(context);
        let wit_event = convert::event_to_wit(event);
        let outcome = {
            let (Some(store), Some(app)) = (self.store.as_mut(), self.app.as_ref()) else {
                return Err(WasmError::Unloaded);
            };
            app.call_dispatch(store, wit_context, &wit_event)
        };
        let update = match outcome {
            Ok(Ok(update)) => update,
            Ok(Err(message)) => {
                self.poison(&message);
                return Err(WasmError::Guest {
                    call: "dispatch",
                    message,
                });
            }
            Err(error) => return Err(self.fatal("dispatch", error)),
        };
        match self.accept(update) {
            Ok(update) => Ok(update),
            Err(error) => {
                self.poison(&error.to_string());
                Err(error)
            }
        }
    }

    fn check_loaded(&self) -> Result<(), WasmError> {
        if self.poisoned.is_some() {
            Err(WasmError::Unloaded)
        } else {
            Ok(())
        }
    }

    fn reset_fuel(&mut self) -> Result<(), WasmError> {
        if let (Some(store), Some(fuel)) = (self.store.as_mut(), self.resources.fuel) {
            store
                .set_fuel(fuel)
                .map_err(|error| WasmError::Resource(error.to_string()))?;
        }
        if let Some(store) = self.store.as_mut() {
            set_deadline(store, self.resources.timeout);
        }
        Ok(())
    }

    fn fatal(&mut self, call: &'static str, error: wasmtime::Error) -> WasmError {
        let error = classify_call(call, error);
        self.poison(&error.to_string());
        error
    }

    fn poison(&mut self, reason: &str) {
        self.store = None;
        self.app = None;
        self.poisoned = Some(reason.to_owned());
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
            .field("resources", &self.resources)
            .field("poisoned", &self.poisoned)
            .finish_non_exhaustive()
    }
}

fn set_deadline(store: &mut Store<StoreData>, timeout: Option<Duration>) {
    let Some(timeout) = timeout else {
        return;
    };
    let tick_ms = EPOCH_TICK.as_millis().max(1);
    let ticks = timeout.as_millis().div_ceil(tick_ms).max(1) as u64;
    store.set_epoch_deadline(ticks);
}

fn classify_instantiate(error: wasmtime::Error) -> WasmError {
    let message = error.to_string();
    if is_memory_limit(&message) {
        WasmError::Resource(message)
    } else {
        WasmError::Instantiate(message)
    }
}

fn classify_call(call: &'static str, error: wasmtime::Error) -> WasmError {
    if let Some(trap) = error.downcast_ref::<wasmtime::Trap>() {
        match trap {
            wasmtime::Trap::OutOfFuel => {
                return WasmError::Resource("out of fuel".to_owned());
            }
            wasmtime::Trap::Interrupt => {
                return WasmError::Resource("execution timed out".to_owned());
            }
            _ => {}
        }
    }
    let message = error.to_string();
    if is_memory_limit(&message) {
        return WasmError::Resource(message);
    }
    WasmError::Guest { call, message }
}

fn is_memory_limit(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("memory") && (lower.contains("limit") || lower.contains("exceed"))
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
