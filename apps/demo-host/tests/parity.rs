//! Cross-host parity: the same app, the same event script, the same semantics.
//!
//! This is the exit test for the web phase. `FilesApp` is mounted twice, once on
//! `TuiHost` and once on `WebHost`, and both hosts receive exactly the same
//! event sequence. After every step the semantic tree, the host-owned focus and
//! the effect list must be identical. Geometry is excluded on purpose: the
//! terminal snaps to cells and the browser to pixels.
//!
//! The native app always runs. The sandboxed variant runs when
//! `TARACEA_FILES_WASM` points at the built `taracea-files` component, which is
//! how CI proves that the artifact itself, and not only the source app, is
//! portable.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use taracea_conformance::files::{FILES_FILTER, FILES_OPEN, FILES_REFRESH, FILES_UP};
use taracea_conformance::{FilesApp, semantic};
use taracea_core::prelude::*;
use taracea_demo_host::FilesBroker;
use taracea_host_core::Broker;
use taracea_host_tui::TuiHost;
use taracea_host_web::WebHost;
use taracea_wasm::WasmApp;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "taracea-parity-{}-{}",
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

fn fixture() -> TempDir {
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"alpha").unwrap();
    std::fs::write(dir.0.join("beta.txt"), b"beta").unwrap();
    std::fs::create_dir(dir.0.join("logs")).unwrap();
    std::fs::write(dir.0.join("logs").join("inner.txt"), b"inner").unwrap();
    for index in 0..24 {
        std::fs::write(dir.0.join(format!("file-{index:02}.txt")), b"x").unwrap();
    }
    dir
}

/// One step of the shared script.
enum Step {
    /// A normalized event delivered to the app.
    Event(Event),
    /// A portable key chord routed by the host.
    Key(KeyChord),
    /// Press Tab until the focused node has this kind.
    Focus(Kind),
    /// Execute the pending `fs.list` call and deliver its single outcome.
    Resolve,
}

fn ctrl_r() -> KeyChord {
    KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    })
}

fn script() -> Vec<Step> {
    vec![
        // Refresh through the app's key shortcut.
        Step::Key(ctrl_r()),
        Step::Resolve,
        // Walk the focus ring; the order must match on both hosts. The filter
        // textbox is the first focusable node.
        Step::Focus(Kind::TextBox),
        // Type into the filter textbox, which now holds focus.
        Step::Key(KeyChord::new(KeyCode::Char('l'))),
        Step::Key(KeyChord::new(KeyCode::Char('o'))),
        Step::Key(KeyChord::new(KeyCode::Char('g'))),
        Step::Key(KeyChord::new(KeyCode::Tab)),
        Step::Key(KeyChord::new(KeyCode::Tab)),
        // Open the first visible row, which is `logs/`.
        Step::Event(
            Event::new(EventKind::Activate)
                .with_action(FILES_OPEN)
                .with_key(0),
        ),
        Step::Resolve,
        // Go back to the parent directory.
        Step::Event(Event::new(EventKind::Activate).with_action(FILES_UP)),
        Step::Resolve,
        // Refresh again from the button action, not the chord.
        Step::Event(Event::activate(NodeId(0)).with_action(FILES_REFRESH)),
        Step::Resolve,
        // Clear the filter through a normalized change event.
        Step::Event(
            Event::new(EventKind::Change)
                .with_action(FILES_FILTER)
                .with_payload(EventPayload::Text(String::new())),
        ),
    ]
}

fn compare(label: &str, tui: &TuiHost, web: &WebHost) {
    let left = semantic(
        tui.tree().expect("a mounted host has a tree"),
        tui.focused(),
        tui.effects(),
    );
    let right = semantic(
        web.tree().expect("a mounted host has a tree"),
        web.focused(),
        web.effects(),
    );
    assert_eq!(
        left,
        right,
        "semantic divergence at {label}\n--- tui ---\n{}\n--- web ---\n{}",
        serde_json::to_string_pretty(&left).unwrap(),
        serde_json::to_string_pretty(&right).unwrap(),
    );
}

fn pending_call(effects: &Effects) -> Option<CallRequest> {
    effects.as_slice().iter().find_map(|effect| match effect {
        Effect::Call(request) => Some(request.clone()),
        _ => None,
    })
}

fn press<A: App, B: App>(
    tui: &mut TuiHost,
    app_tui: &mut A,
    web: &mut WebHost,
    app_web: &mut B,
    chord: KeyChord,
    label: &str,
) {
    let routed_tui = tui.key(chord);
    let routed_web = web.key(chord);
    assert_eq!(
        routed_tui, routed_web,
        "key routing diverged at {label}: {chord:?}"
    );
    for event in routed_tui {
        tui.dispatch(app_tui, event.clone()).unwrap();
        web.dispatch(app_web, event).unwrap();
    }
}

fn focused_kind(host: &TuiHost) -> Option<Kind> {
    let tree = host.tree()?;
    host.focused()
        .and_then(|id| tree.node(id))
        .map(|node| node.kind)
}

fn run<A: App, B: App>(
    broker: &FilesBroker,
    script: &[Step],
    tui: &mut TuiHost,
    app_tui: &mut A,
    web: &mut WebHost,
    app_web: &mut B,
) {
    TuiHost::mount(tui, app_tui).unwrap();
    WebHost::mount(web, app_web).unwrap();
    compare("mount", tui, web);

    for (index, step) in script.iter().enumerate() {
        let label = format!("step {index}");
        match step {
            Step::Event(event) => {
                tui.dispatch(app_tui, event.clone()).unwrap();
                web.dispatch(app_web, event.clone()).unwrap();
            }
            Step::Key(chord) => {
                press(tui, app_tui, web, app_web, *chord, &label);
            }
            Step::Focus(kind) => {
                let mut found = false;
                for _ in 0..16 {
                    if focused_kind(tui) == Some(*kind) {
                        found = true;
                        break;
                    }
                    press(
                        tui,
                        app_tui,
                        web,
                        app_web,
                        KeyChord::new(KeyCode::Tab),
                        &label,
                    );
                }
                assert!(found, "{label}: no {kind:?} in the focus ring");
            }
            Step::Resolve => {
                let request_tui = pending_call(tui.effects());
                let request_web = pending_call(web.effects());
                assert_eq!(request_tui, request_web, "pending call diverged at {label}");
                let request = request_tui.unwrap_or_else(|| panic!("no pending call at {label}"));
                assert_eq!(request.op, "fs.list");
                let outcome = broker.call(&request);
                let event = Event::result(request.request, outcome);
                tui.dispatch(app_tui, event.clone()).unwrap();
                web.dispatch(app_web, event).unwrap();
            }
        }
        compare(&label, tui, web);
    }
}

fn hosts() -> (TuiHost, WebHost) {
    let tui_context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let mut web_context = Context::new(Platform::Web, Size::new(1280.0, 800.0));
    web_context.theme = Theme::Dark;
    (
        TuiHost::new(tui_context).unwrap(),
        WebHost::new(web_context).unwrap(),
    )
}

#[test]
fn the_native_app_has_host_parity() {
    let dir = fixture();
    let broker = FilesBroker::new(&dir.0).unwrap();
    let (mut tui, mut web) = hosts();
    let context_tui = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let context_web = Context::new(Platform::Web, Size::new(1280.0, 800.0));
    let mut app_tui = FilesApp::init(&context_tui);
    let mut app_web = FilesApp::init(&context_web);
    run(
        &broker,
        &script(),
        &mut tui,
        &mut app_tui,
        &mut web,
        &mut app_web,
    );
}

#[test]
fn the_sandboxed_app_has_host_parity() {
    let Ok(path) = std::env::var("TARACEA_FILES_WASM") else {
        eprintln!("TARACEA_FILES_WASM is unset; skipping the sandboxed parity run");
        return;
    };
    let dir = fixture();
    let broker = FilesBroker::new(&dir.0).unwrap();
    let (mut tui, mut web) = hosts();
    let mut app_tui = WasmApp::from_file(&path).unwrap();
    let mut app_web = WasmApp::from_file(&path).unwrap();
    run(
        &broker,
        &script(),
        &mut tui,
        &mut app_tui,
        &mut web,
        &mut app_web,
    );
    assert_eq!(app_tui.error(), None);
    assert_eq!(app_web.error(), None);
}
