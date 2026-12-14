//! Runs the files app in the terminal with the real filesystem broker.
//!
//! ```sh
//! cargo run -p taracea-demo-host --bin taracea-files-tui -- /path/to/dir
//! ```
//!
//! Tab moves focus, Enter/Space activate, the mouse clicks and scrolls,
//! `Ctrl+R` refreshes and `Ctrl+Q` quits.

use std::error::Error;

use taracea_conformance::FilesApp;
use taracea_demo_host::FilesBroker;
use taracea_host_tui::TerminalOptions;
use taracea_host_tui::terminal;

fn main() -> Result<(), Box<dyn Error>> {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let broker = FilesBroker::new(root)?;
    terminal::run_new_with_broker::<FilesApp, _>(&broker, TerminalOptions::new())?;
    Ok(())
}
