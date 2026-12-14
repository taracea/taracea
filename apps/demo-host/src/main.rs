//! Non-interactive smoke run: load the files component, refresh through the
//! real filesystem broker and print the resulting status.
//!
//! ```sh
//! cargo run -p taracea-demo-host -- files.wasm /path/to/dir
//! ```

use std::error::Error;

use taracea_core::prelude::*;
use taracea_demo_host::{FilesBroker, drive_wasm};
use taracea_wasm::WasmHost;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let wasm = args.next().unwrap_or_else(|| "files.wasm".to_owned());
    let root = args.next().unwrap_or_else(|| ".".to_owned());

    let context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
    let broker = FilesBroker::new(&root)?;
    let mut guest = WasmHost::from_file(&wasm)?;
    let mut update = guest.init(&context)?;

    if let Some(node) = update
        .tree
        .nodes
        .iter()
        .find(|node| node.kind == Kind::Button && node.props.text.as_deref() == Some("Refresh"))
        && let Some(action) = node.props.action
    {
        update = guest.dispatch(&context, &Event::activate(node.id).with_action(action))?;
        update = drive_wasm(&mut guest, &context, update, &broker)?;
    }

    let status = update
        .tree
        .nodes
        .iter()
        .find(|node| node.role == Role::Status)
        .and_then(|node| node.props.text.as_deref())
        .unwrap_or("(no status)");
    println!("nodes: {}", update.tree.len());
    println!("status: {status}");
    println!("root: {}", broker.root().display());
    Ok(())
}
