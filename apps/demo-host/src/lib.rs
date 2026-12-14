//! The demo embedder and its real filesystem broker.
//!
//! This crate is not part of the UI framework. It shows the intended split:
//! `taracea-wasm` owns the sandboxed instance, `taracea-host-tui` renders it,
//! `taracea-host-web-wasm` returns the browser frame and this crate owns
//! operation names, filesystem grants and the JSON payloads.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub mod broker;
pub mod desktop;
pub mod drive;
pub mod web;

pub use broker::{AuditEntry, CallBudget, CallGuard, DEFAULT_MAX_IN_FLIGHT, FilesBroker};
pub use drive::{DriveError, drive_wasm};
