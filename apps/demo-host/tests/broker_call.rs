//! End-to-end `call` coverage: native app through the terminal host and the
//! sandboxed component through wasmtime.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use taracea_conformance::FilesApp;
use taracea_core::prelude::*;
use taracea_demo_host::{FilesBroker, drive_wasm};
use taracea_host_tui::TuiHost;
use taracea_wasm::{WasmApp, WasmHost};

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
fn the_native_app_navigates_and_scrolls() {
    let dir = TempDir::new();
    let sub = dir.0.join("logs");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("inner.txt"), b"inner").unwrap();
    for index in 0..30 {
        std::fs::write(dir.0.join(format!("file-{index:02}.txt")), b"x").unwrap();
    }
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
    assert_eq!(app.entries().len(), 31);
    assert!(host.screen().text().contains("file-00.txt"));

    let logs = row_with_text(host.tree().unwrap(), "logs/");
    host.focus_node(logs);
    assert!(
        host.screen().text().contains("logs/"),
        "the focused row scrolls into view"
    );

    host.dispatch_key_with(&mut app, KeyChord::new(KeyCode::Enter), &broker)
        .unwrap();
    assert_eq!(app.path(), "logs");
    assert!(
        host.screen().text().contains("inner.txt"),
        "{}",
        host.screen().text()
    );

    let up = host
        .tree()
        .unwrap()
        .nodes
        .iter()
        .find(|node| node.props.action == Some(taracea_conformance::files::FILES_UP))
        .map(|node| node.id)
        .unwrap();
    host.focus_node(up);
    host.dispatch_key_with(&mut app, KeyChord::new(KeyCode::Enter), &broker)
        .unwrap();
    assert_eq!(app.path(), ".");
    assert!(host.screen().text().contains("file-00.txt"));
}

fn row_with_text(tree: &Tree, text: &str) -> NodeId {
    tree.nodes
        .iter()
        .find(|node| {
            node.kind == Kind::Row
                && node.children.iter().any(|child| {
                    tree.node(*child)
                        .and_then(|child| child.props.text.as_deref())
                        == Some(text)
                })
        })
        .map(|node| node.id)
        .expect("row")
}

#[test]
fn the_native_app_clicks_through_the_listing() {
    let dir = TempDir::new();
    let logs = dir.0.join("logs");
    std::fs::create_dir(&logs).unwrap();
    std::fs::write(logs.join("inner.txt"), b"inner").unwrap();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").unwrap();
    let broker = FilesBroker::new(&dir.0).unwrap();

    let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let mut app = FilesApp::init(&context);
    let mut host = TuiHost::new(context).unwrap();
    host.mount(&mut app).unwrap();

    let refresh = host
        .tree()
        .unwrap()
        .nodes
        .iter()
        .find(|node| node.props.action == Some(taracea_conformance::files::FILES_REFRESH))
        .map(|node| node.id)
        .unwrap();
    click_node(&mut host, &mut app, &broker, refresh);
    assert_eq!(app.entries().len(), 2);
    assert!(host.screen().text().contains("logs/"));

    let row = row_with_text(host.tree().unwrap(), "logs/");
    click_node(&mut host, &mut app, &broker, row);
    assert_eq!(app.path(), "logs");
    assert!(host.screen().text().contains("inner.txt"));
}

fn click_node(host: &mut TuiHost, app: &mut FilesApp, broker: &FilesBroker, id: NodeId) {
    let rect = host.snapped().unwrap().rects[id.index()];
    let cell = host.cell();
    let x = (rect.x as f32 + rect.width as f32 / 2.0) * cell.width;
    let y = (rect.y as f32 + rect.height as f32 / 2.0) * cell.height;
    for event in host.click(x, y) {
        host.dispatch_with(app, event, broker).unwrap();
    }
}

#[test]
fn typing_in_the_filter_updates_the_listing() {
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"a").unwrap();
    std::fs::write(dir.0.join("beta.txt"), b"b").unwrap();
    let broker = FilesBroker::new(&dir.0).unwrap();

    let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let mut app = FilesApp::init(&context);
    let mut host = TuiHost::new(context).unwrap();
    host.mount(&mut app).unwrap();

    let refresh = KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    host.dispatch_key_with(&mut app, refresh, &broker).unwrap();
    let filter = host
        .tree()
        .unwrap()
        .nodes
        .iter()
        .find(|node| node.props.action == Some(taracea_conformance::files::FILES_FILTER))
        .map(|node| node.id)
        .unwrap();
    host.focus_node(filter);

    for ch in ['b', 'e'] {
        host.dispatch_key(&mut app, KeyChord::new(KeyCode::Char(ch)))
            .unwrap();
    }
    assert_eq!(app.filter(), "be");
    assert!(host.screen().text().contains("beta.txt"));
    assert!(!host.screen().text().contains("alpha.txt"));
}

#[test]
fn the_sandboxed_component_runs_in_the_tui_host() {
    let Ok(wasm) = std::env::var("TARACEA_FILES_WASM") else {
        eprintln!("TARACEA_FILES_WASM is not set; skipping the sandboxed session");
        return;
    };
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").unwrap();
    let logs = dir.0.join("logs");
    std::fs::create_dir(&logs).unwrap();
    std::fs::write(logs.join("inner.txt"), b"inner").unwrap();
    let broker = FilesBroker::new(&dir.0).unwrap();

    let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let mut app = WasmApp::from_file(wasm).unwrap();
    let mut host = TuiHost::new(context).unwrap();
    host.mount_with(&mut app, &broker).unwrap();
    assert_eq!(app.error(), None);
    assert!(
        host.screen().text().contains("Files · ."),
        "{}",
        host.screen().text()
    );

    let refresh = KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    host.dispatch_key_with(&mut app, refresh, &broker).unwrap();
    assert_eq!(app.error(), None);
    assert!(
        host.screen().text().contains("alpha.txt"),
        "{}",
        host.screen().text()
    );

    let row = row_with_text(host.tree().unwrap(), "logs/");
    host.focus_node(row);
    host.dispatch_key_with(&mut app, KeyChord::new(KeyCode::Enter), &broker)
        .unwrap();
    assert_eq!(app.error(), None);
    assert!(
        host.screen().text().contains("Files · logs"),
        "{}",
        host.screen().text()
    );
    assert!(
        host.screen().text().contains("inner.txt"),
        "{}",
        host.screen().text()
    );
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
