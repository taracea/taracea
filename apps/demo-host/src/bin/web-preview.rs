//! Static test server and demo broker for the browser-side WebUI.
//!
//! The app and the DOM host run in the browser as WebAssembly components
//! transpiled with `jco`. This server only serves the generated bindings, the
//! static assets and a demo `/api/call` broker. Anthracite or another embedder
//! replaces that endpoint with its own operation transport.
//!
//! ```sh
//! scripts/build-web.sh
//! cargo run -p taracea-demo-host --bin taracea-files-web -- /path/to/dir
//! ```
//!
//! The server binds `0.0.0.0:5180` by default.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use taracea_demo_host::FilesBroker;
use taracea_demo_host::web::WebServer;

const ADDRESS: &str = "0.0.0.0:5180";

fn main() -> Result<(), Box<dyn Error>> {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let budget = std::env::var("TARACEA_CALL_BUDGET")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(taracea_demo_host::DEFAULT_MAX_IN_FLIGHT);
    let broker = Arc::new(FilesBroker::with_budget(&root, budget)?);
    let generated = std::env::var("TARACEA_WEB_GENERATED")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/web/generated")));
    if !generated.is_dir() {
        eprintln!(
            "warning: generated bindings not found at {}; run scripts/build-web.sh",
            generated.display()
        );
    }
    let address = std::env::var("TARACEA_WEB_ADDR").unwrap_or_else(|_| ADDRESS.to_owned());
    let server = WebServer::bind(&address, broker, generated)?;
    println!("Taracea WebUI on http://{address}");
    println!("broker root: {}", server.broker().root().display());
    println!("call budget: {}", server.broker().budget().max());
    println!("generated:   {}", server.generated().display());
    server.serve();
    Ok(())
}
