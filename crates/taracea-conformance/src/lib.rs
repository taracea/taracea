//! Conformance kit for Taracea.
//!
//! A scripted app produces deterministic updates; the harness validates every
//! tree and effect list; the golden module projects them into the JSON format
//! from `docs/contracts/goldens.md`.
//!
//! ```
//! use taracea_conformance::app::DemoApp;
//! use taracea_conformance::harness::run_script;
//! use taracea_core::prelude::*;
//!
//! let context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
//! let mut app = DemoApp::init(&context);
//! let updates = run_script(&mut app, &context, [Event::context()]).unwrap();
//! assert_eq!(updates.len(), 1);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

pub mod app;
pub mod files;
pub mod golden;
pub mod harness;
pub mod parity;

pub use app::DemoApp;
pub use files::FilesApp;
pub use golden::{envelope, update_envelope};
pub use harness::{HarnessError, run_script, run_script_with_limits};
pub use parity::semantic;
