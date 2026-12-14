//! Runs the sandboxed files component in the terminal.
//!
//! ```sh
//! cargo run -p taracea-demo-host --bin taracea-files-wasm-tui -- \
//!   files.wasm /path/to/dir
//! ```
//!
//! Unlike `taracea-files-tui`, the app is the wasm artifact: the guest is
//! instantiated in wasmtime, every update is validated, and the terminal host
//! only ever sees trees and effects. Tab moves focus, Enter/Space activate, the
//! mouse clicks and scrolls, `Ctrl+R` refreshes and `Ctrl+Q` quits.

use std::error::Error;

use taracea_demo_host::FilesBroker;
use taracea_host_tui::TerminalOptions;
use taracea_host_tui::terminal;
use taracea_wasm::WasmApp;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let wasm = args.next().unwrap_or_else(|| "files.wasm".to_owned());
    let root = args.next().unwrap_or_else(|| ".".to_owned());

    let broker = FilesBroker::new(root)?;
    let mut app = WasmApp::from_file(wasm)?;
    terminal::run_with_broker(&mut app, &broker, TerminalOptions::new())?;
    Ok(())
}
