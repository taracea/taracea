//! Desktop shell for the files demo.
//!
//! It serves the same page as the browser host on an ephemeral loopback port
//! and opens it in a native window. On Linux the shell is GTK: a menu bar,
//! native folder dialog and drag and drop. The app, the renderer and the broker
//! are the ones the TUI and the browser already use.
//!
//! ```sh
//! scripts/build-web.sh
//! cargo run -p taracea-demo-host --bin taracea-files-desktop \
//!   --features desktop -- /path/to/dir
//! ```
//!
//! `--smoke` boots the page, waits for a non-empty frame and exits; it is meant
//! for a headless runner (`scripts/smoke-desktop.sh`). `--open PATH` is the
//! deep link: the first instance adopts the directory, a second one forwards it
//! to the running instance over the loopback control port and exits.

use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use taracea_demo_host::FilesBroker;
use taracea_demo_host::web::WebServer;
use taracea_host_desktop::{DesktopOptions, OpenRoot, run};

const SMOKE_DEADLINE: Duration = Duration::from_secs(30);
/// Control port for single-instance forwarding.
const CONTROL_ADDR: &str = "127.0.0.1:49731";

fn main() -> Result<(), Box<dyn Error>> {
    let mut root = None;
    let mut open = None;
    let mut smoke = false;
    let mut generated = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--smoke" => smoke = true,
            "--root" => root = args.next(),
            "--open" => open = args.next().map(PathBuf::from),
            "--generated" => generated = args.next(),
            other => root = Some(other.to_owned()),
        }
    }
    let root = open
        .as_ref()
        .map(|path| path.display().to_string())
        .or(root)
        .unwrap_or_else(|| ".".to_owned());

    // The control port is the single-instance lock. A second instance forwards
    // its deep link and exits; the running one picks it up on its open channel.
    let (open_tx, open_rx) = mpsc::channel::<PathBuf>();
    let listener = match TcpListener::bind(CONTROL_ADDR) {
        Ok(listener) => listener,
        Err(_) => {
            if let Some(path) = open.as_ref() {
                match forward_open(path) {
                    Ok(()) => println!("forwarded {} to the running instance", path.display()),
                    Err(error) => eprintln!(
                        "another instance holds {CONTROL_ADDR} and could not be reached: {error}"
                    ),
                }
            } else {
                println!("Taracea Desktop is already running");
            }
            return Ok(());
        }
    };
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_ok()
                && let Some(path) = line.trim_end().strip_prefix("OPEN ")
            {
                let _ = open_tx.send(PathBuf::from(path));
            }
        }
    });

    let broker = Arc::new(FilesBroker::with_budget(
        &root,
        taracea_demo_host::DEFAULT_MAX_IN_FLIGHT,
    )?);
    let generated = generated
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/web/generated")));
    if !generated.is_dir() {
        eprintln!(
            "warning: generated bindings not found at {}; run scripts/build-web.sh",
            generated.display()
        );
    }

    let server = WebServer::bind("127.0.0.1:0", Arc::clone(&broker), generated)?;
    let url = server.url()?;
    println!("Taracea Desktop on {url}");
    println!("broker root: {}", broker.root().display());
    let _server = server.spawn();

    let open_broker = Arc::clone(&broker);
    let on_open: OpenRoot = Arc::new(move |path: &Path| match open_broker.set_root(path) {
        Ok(root) => println!("root: {}", root.display()),
        Err(error) => eprintln!("open {}: {error}", path.display()),
    });

    run(DesktopOptions {
        title: "Taracea Files".to_owned(),
        url,
        smoke: smoke.then_some(SMOKE_DEADLINE),
        on_open: Some(on_open),
        open_requests: Some(open_rx),
        ..DesktopOptions::default()
    })?;
    if smoke {
        println!("desktop smoke: ok");
    }
    Ok(())
}

fn forward_open(path: &Path) -> std::io::Result<()> {
    let mut stream = TcpStream::connect(CONTROL_ADDR)?;
    writeln!(stream, "OPEN {}", path.display())?;
    stream.flush()
}
