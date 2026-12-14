//! Generated WIT bindings for the Taracea app ABI and conversions to
//! [`taracea_core`] types.

#![forbid(unsafe_code)]
#![allow(missing_docs)] // generated bindings are documented by the WIT file
#![allow(clippy::too_many_arguments)] // generated canonical ABI shims

/// The generated guest bindings.
pub mod bindings {
    wit_bindgen::generate!({
        path: "wit",
        world: "guest",
        pub_export_macro: true,
        default_bindings_module: "taracea_abi::bindings",
    });
}

pub use bindings::Guest;
pub use bindings::taracea::app::types;

pub mod convert;
