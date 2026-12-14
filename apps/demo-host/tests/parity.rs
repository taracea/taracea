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
use taracea_headless::HeadlessHost;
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

fn compare(label: &str, tui: &TuiHost, web: &WebHost, headless: &HeadlessHost) {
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

    // The headless host owns no focus, so compare its tree and effects against
    // the same projection with focus cleared. It still proves that the tree and
    // the effect list do not depend on the rendering medium.
    let neutral = semantic(tui.tree().unwrap(), None, tui.effects());
    let tree_only = semantic(
        headless.tree().expect("a mounted host has a tree"),
        None,
        headless.effects(),
    );
    assert_eq!(
        neutral,
        tree_only,
        "tree or effects diverged at {label}\n--- tui ---\n{}\n--- headless ---\n{}",
        serde_json::to_string_pretty(&neutral).unwrap(),
        serde_json::to_string_pretty(&tree_only).unwrap(),
    );
}

fn pending_call(effects: &Effects) -> Option<CallRequest> {
    effects.as_slice().iter().find_map(|effect| match effect {
        Effect::Call(request) => Some(request.clone()),
        _ => None,
    })
}

struct Bench<'a, A: App, B: App, C: App> {
    tui: &'a mut TuiHost,
    app_tui: &'a mut A,
    web: &'a mut WebHost,
    app_web: &'a mut B,
    headless: &'a mut HeadlessHost,
    app_headless: &'a mut C,
}

fn press<A: App, B: App, C: App>(bench: &mut Bench<'_, A, B, C>, chord: KeyChord, label: &str) {
    let routed_tui = bench.tui.key(chord);
    let routed_web = bench.web.key(chord);
    assert_eq!(
        routed_tui, routed_web,
        "key routing diverged at {label}: {chord:?}"
    );
    for event in routed_tui {
        bench.tui.dispatch(bench.app_tui, event.clone()).unwrap();
        bench.web.dispatch(bench.app_web, event.clone()).unwrap();
        bench.headless.dispatch(bench.app_headless, event).unwrap();
    }
}

fn focused_kind(host: &TuiHost) -> Option<Kind> {
    let tree = host.tree()?;
    host.focused()
        .and_then(|id| tree.node(id))
        .map(|node| node.kind)
}

fn run<A: App, B: App, C: App>(
    broker: &FilesBroker,
    script: &[Step],
    bench: &mut Bench<'_, A, B, C>,
) {
    TuiHost::mount(bench.tui, bench.app_tui).unwrap();
    WebHost::mount(bench.web, bench.app_web).unwrap();
    HeadlessHost::mount(bench.headless, bench.app_headless).unwrap();
    compare("mount", bench.tui, bench.web, bench.headless);

    for (index, step) in script.iter().enumerate() {
        let label = format!("step {index}");
        match step {
            Step::Event(event) => {
                bench.tui.dispatch(bench.app_tui, event.clone()).unwrap();
                bench.web.dispatch(bench.app_web, event.clone()).unwrap();
                bench
                    .headless
                    .dispatch(bench.app_headless, event.clone())
                    .unwrap();
            }
            Step::Key(chord) => {
                press(bench, *chord, &label);
            }
            Step::Focus(kind) => {
                let mut found = false;
                for _ in 0..16 {
                    if focused_kind(bench.tui) == Some(*kind) {
                        found = true;
                        break;
                    }
                    press(bench, KeyChord::new(KeyCode::Tab), &label);
                }
                assert!(found, "{label}: no {kind:?} in the focus ring");
            }
            Step::Resolve => {
                let request_tui = pending_call(bench.tui.effects());
                let request_web = pending_call(bench.web.effects());
                let request_headless = pending_call(bench.headless.effects());
                assert_eq!(request_tui, request_web, "pending call diverged at {label}");
                assert_eq!(
                    request_tui, request_headless,
                    "headless pending call diverged at {label}"
                );
                let request = request_tui.unwrap_or_else(|| panic!("no pending call at {label}"));
                assert_eq!(request.op, "fs.list");
                let outcome = broker.call(&request);
                let event = Event::result(request.request, outcome);
                bench.tui.dispatch(bench.app_tui, event.clone()).unwrap();
                bench.web.dispatch(bench.app_web, event.clone()).unwrap();
                bench.headless.dispatch(bench.app_headless, event).unwrap();
            }
        }
        compare(&label, bench.tui, bench.web, bench.headless);
    }
}

fn hosts() -> (TuiHost, WebHost, HeadlessHost) {
    let tui_context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let mut web_context = Context::new(Platform::Web, Size::new(1280.0, 800.0));
    web_context.theme = Theme::Dark;
    let headless_context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
    (
        TuiHost::new(tui_context).unwrap(),
        WebHost::new(web_context).unwrap(),
        HeadlessHost::new(headless_context),
    )
}

#[test]
fn the_native_app_has_host_parity() {
    let dir = fixture();
    let broker = FilesBroker::new(&dir.0).unwrap();
    let (mut tui, mut web, mut headless) = hosts();
    let context_tui = Context::new(Platform::Tui, Size::new(640.0, 384.0));
    let context_web = Context::new(Platform::Web, Size::new(1280.0, 800.0));
    let context_headless = Context::new(Platform::Headless, Size::new(800.0, 600.0));
    let mut app_tui = FilesApp::init(&context_tui);
    let mut app_web = FilesApp::init(&context_web);
    let mut app_headless = FilesApp::init(&context_headless);
    let mut bench = Bench {
        tui: &mut tui,
        app_tui: &mut app_tui,
        web: &mut web,
        app_web: &mut app_web,
        headless: &mut headless,
        app_headless: &mut app_headless,
    };
    run(&broker, &script(), &mut bench);
}

#[test]
fn the_sandboxed_app_has_host_parity() {
    let Ok(path) = std::env::var("TARACEA_FILES_WASM") else {
        eprintln!("TARACEA_FILES_WASM is unset; skipping the sandboxed parity run");
        return;
    };
    let dir = fixture();
    let broker = FilesBroker::new(&dir.0).unwrap();
    let (mut tui, mut web, mut headless) = hosts();
    let mut app_tui = WasmApp::from_file(&path).unwrap();
    let mut app_web = WasmApp::from_file(&path).unwrap();
    let mut app_headless = WasmApp::from_file(&path).unwrap();
    let mut bench = Bench {
        tui: &mut tui,
        app_tui: &mut app_tui,
        web: &mut web,
        app_web: &mut app_web,
        headless: &mut headless,
        app_headless: &mut app_headless,
    };
    run(&broker, &script(), &mut bench);
    assert_eq!(app_tui.error(), None);
    assert_eq!(app_web.error(), None);
    assert_eq!(app_headless.error(), None);
}
