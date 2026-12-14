//! End-to-end `call` coverage: native app through the terminal host and the
//! sandboxed component through wasmtime.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use taracea_conformance::FilesApp;
use taracea_core::prelude::*;
use taracea_demo_host::{FilesBroker, drive_wasm};
use taracea_host_tui::TuiHost;
use taracea_wasm::WasmHost;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "taracea-call-{}-{}",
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

fn refresh_node(tree: &Tree) -> (NodeId, u32) {
    tree.nodes
        .iter()
        .find(|node| node.kind == Kind::Button && node.props.text.as_deref() == Some("Refresh"))
        .and_then(|node| node.props.action.map(|action| (node.id, action)))
        .expect("refresh button")
}

#[test]
fn the_native_app_executes_a_call_through_the_tui_host() {
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").unwrap();
    std::fs::create_dir(dir.0.join("logs")).unwrap();
    let broker = FilesBroker::new(&dir.0).unwrap();

    let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let mut app = FilesApp::init(&context);
    let mut host = TuiHost::new(context).unwrap();
    host.mount(&mut app).unwrap();

    let chord = KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    host.dispatch_key_with(&mut app, chord, &broker).unwrap();

    assert_eq!(app.entries().len(), 2);
    assert_eq!(app.message(), "2 entries");
    assert_eq!(app.pending(), None);
    assert!(host.screen().text().contains("alpha.txt"));
}

#[test]
fn the_sandboxed_component_executes_a_call() {
    let Ok(wasm) = std::env::var("TARACEA_FILES_WASM") else {
        eprintln!("TARACEA_FILES_WASM is not set; skipping the sandboxed call");
        return;
    };
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").unwrap();
    let broker = FilesBroker::new(&dir.0).unwrap();

    let context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
    let mut guest = WasmHost::from_file(wasm).unwrap();
    let mut update = guest.init(&context).unwrap();

    let (node, action) = refresh_node(&update.tree);
    update = guest
        .dispatch(&context, &Event::activate(node).with_action(action))
        .unwrap();
    assert!(matches!(
        &update.effects.as_slice()[0],
        Effect::Call(call) if call.op == "fs.list"
    ));

    update = drive_wasm(&mut guest, &context, update, &broker).unwrap();
    assert!(
        update
            .tree
            .nodes
            .iter()
            .any(|node| node.props.text.as_deref() == Some("alpha.txt"))
    );
    assert!(update.tree.nodes.iter().any(|node| {
        node.role == Role::Status && node.props.text.as_deref() == Some("1 entry")
    }));
}
