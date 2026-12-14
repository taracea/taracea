//! Desktop shell for the files demo.
//!
//! It serves the same page as the browser host on an ephemeral loopback port,
//! then opens it in a `winit` + `wry` window. The app, the renderer and the
//! broker are the ones the TUI and the browser already use.
//!
//! ```sh
//! scripts/build-web.sh
//! cargo run -p taracea-demo-host --bin taracea-files-desktop \
//!   --features desktop -- /path/to/dir
//! ```
//!
//! `--smoke` boots the page, waits for a non-empty frame and exits; it is meant
//! for a headless runner (`scripts/smoke-desktop.sh`).

use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use taracea_demo_host::FilesBroker;
use taracea_demo_host::web::WebServer;
use taracea_host_desktop::{DesktopOptions, run};

const SMOKE_DEADLINE: Duration = Duration::from_secs(30);

fn main() -> Result<(), Box<dyn Error>> {
    let mut root = None;
    let mut smoke = false;
    let mut generated = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--smoke" => smoke = true,
            "--root" => root = args.next(),
            "--generated" => generated = args.next(),
            other => root = Some(other.to_owned()),
        }
    }
    let root = root.unwrap_or_else(|| ".".to_owned());
    let broker = FilesBroker::with_budget(&root, taracea_demo_host::DEFAULT_MAX_IN_FLIGHT)?;
    let generated = generated
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/web/generated")));
    if !generated.is_dir() {
        eprintln!(
            "warning: generated bindings not found at {}; run scripts/build-web.sh",
            generated.display()
        );
    }

    let server = WebServer::bind("127.0.0.1:0", broker, generated)?;
    let url = server.url()?;
    println!("Taracea Desktop on {url}");
    println!("broker root: {}", server.broker().root().display());
    let _server = server.spawn();

    run(DesktopOptions {
        title: "Taracea Files".to_owned(),
        url,
        smoke: smoke.then_some(SMOKE_DEADLINE),
        ..DesktopOptions::default()
    })?;
    if smoke {
        println!("desktop smoke: ok");
    }
    Ok(())
}
