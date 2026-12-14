//! The desktop sandboxed engine against the real app component.
//!
//! Runs when `TARACEA_FILES_WASM` points at the built `taracea-files`
//! component, the same artifact the browser host uses. It proves the desktop
//! runtime loads the component in wasmtime, routes `fs.list` to the broker and
//! dispatches keys through the shared web host.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use taracea_demo_host::FilesBroker;
use taracea_demo_host::desktop::DesktopEngine;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "taracea-desktop-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn lines(frame: &Value) -> String {
    frame["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|node| node["lines"].as_array())
        .flatten()
        .filter_map(|line| line["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_desktop_engine_runs_the_component_and_routes_calls() {
    let Ok(path) = std::env::var("TARACEA_FILES_WASM") else {
        eprintln!("TARACEA_FILES_WASM is unset; skipping the desktop engine run");
        return;
    };
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").unwrap();
    std::fs::create_dir(dir.0.join("logs")).unwrap();
    let broker = Arc::new(FilesBroker::new(&dir.0).unwrap());
    let mut engine = DesktopEngine::new(&path, broker).unwrap();

    let started = engine
        .command(
            "start",
            &json!({
                "viewport": {"width": 800.0, "height": 600.0},
                "theme": "dark",
                "color": "srgb",
                "metrics": null,
            }),
        )
        .unwrap();
    assert!(!started["nodes"].as_array().unwrap().is_empty());

    let frame = engine.command("refresh", &json!({})).unwrap();
    let text = lines(&frame);
    assert!(text.contains("alpha.txt"), "listing rendered: {text}");
    assert!(text.contains("logs"), "listing rendered: {text}");

    // Tab focuses the filter textbox, then typing edits through the shared host.
    let _ = engine.command("key", &json!({"code": "tab"})).unwrap();
    let _ = engine
        .command("key", &json!({"code": "char", "text": "a"}))
        .unwrap();
    let frame = engine
        .command("key", &json!({"code": "char", "text": "l"}))
        .unwrap();
    assert!(frame["focus"].is_number(), "the filter is focused");
    assert!(
        lines(&frame).contains("al"),
        "typed text reaches the textbox"
    );
}
