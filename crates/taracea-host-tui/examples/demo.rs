//! Runs the deterministic conformance app in the terminal.
//!
//! ```sh
//! cargo run -p taracea-host-tui --example demo
//! ```

use taracea_conformance::DemoApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    taracea_host_tui::terminal::run_new::<DemoApp>()?;
    Ok(())
}
