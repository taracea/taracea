//! Deterministic fuzzing for the surfaces that accept untrusted input.
//!
//! This is not a coverage-guided fuzzer: a fixed-seed PRNG explores malformed
//! trees, broker payloads, events and component bytes, so a regression shows up
//! as a panic in CI. The seeds are stable, which keeps failures reproducible.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use taracea_conformance::FilesApp;
use taracea_core::prelude::*;
use taracea_demo_host::FilesBroker;
use taracea_demo_host::broker::{MAX_AUDIT, MAX_PARAMS};
use taracea_host_core::Broker;
use taracea_wasm::WasmHost;

/// xorshift64*, deterministic across platforms.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, max: u64) -> u64 {
        self.next() % max.max(1)
    }

    fn bytes(&mut self, max: usize) -> Vec<u8> {
        let len = self.below(max as u64 + 1) as usize;
        (0..len).map(|_| (self.next() & 0xff) as u8).collect()
    }

    fn word(&mut self, max: usize) -> String {
        let len = self.below(max as u64 + 1) as usize;
        (0..len)
            .map(|_| (b'a' + (self.next() % 26) as u8) as char)
            .collect()
    }
}

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "taracea-fuzz-{}-{}",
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

fn node(index: usize, children: Vec<NodeId>) -> Node {
    Node {
        id: NodeId(index as u32),
        key: None,
        kind: Kind::Text,
        role: Role::None,
        state: NodeState::default(),
        props: Props::default(),
        children,
    }
}

fn random_tree(rng: &mut Rng, size: usize) -> Tree {
    let mut nodes = Vec::with_capacity(size);
    for index in 0..size {
        let count = rng.below(4) as usize;
        let children = (0..count)
            .map(|_| NodeId(rng.below(size as u64 + 2) as u32))
            .collect();
        let mut item = node(index, children);
        if rng.below(3) == 0 {
            item.key = Some(rng.next());
        }
        nodes.push(item);
    }
    Tree {
        root: NodeId(0),
        nodes,
    }
}

#[test]
fn random_trees_never_panic_the_validator() {
    let mut rng = Rng::new(0x7A9C_1D2E_3F4B_5A6C);
    let mut accepted = 0;
    for _ in 0..1_000 {
        let size = rng.below(200) as usize;
        let tree = random_tree(&mut rng, size);
        if tree.validate().is_ok() {
            accepted += 1;
        }
    }
    // The generator must reach real trees too, or the test is vacuous.
    assert!(accepted > 0, "no generated tree was valid");
}

#[test]
fn a_tree_deeper_than_the_limit_is_rejected() {
    let depth = 80;
    let nodes = (0..depth)
        .map(|index| {
            let children = if index + 1 < depth {
                vec![NodeId(index as u32 + 1)]
            } else {
                Vec::new()
            };
            node(index, children)
        })
        .collect();
    let tree = Tree {
        root: NodeId(0),
        nodes,
    };
    assert!(tree.validate().is_err());
}

fn random_event(rng: &mut Rng) -> Event {
    let kind = match rng.below(9) {
        0 => EventKind::Activate,
        1 => EventKind::Change,
        2 => EventKind::Submit,
        3 => EventKind::Focus,
        4 => EventKind::Blur,
        5 => EventKind::Key,
        6 => EventKind::Pointer,
        7 => EventKind::Context,
        _ => EventKind::Result,
    };
    let mut event = Event::new(kind);
    if rng.below(2) == 0 {
        event = event.with_node(NodeId(rng.below(64) as u32));
    }
    if rng.below(2) == 0 {
        event = event.with_action(rng.below(8) as u32);
    }
    if rng.below(2) == 0 {
        event = event.with_key(rng.next());
    }
    match rng.below(4) {
        0 => event.with_payload(EventPayload::Text(rng.word(200))),
        1 => {
            let code = match rng.below(6) {
                0 => KeyCode::Char((b'a' + (rng.next() % 26) as u8) as char),
                1 => KeyCode::Enter,
                2 => KeyCode::Tab,
                3 => KeyCode::Backspace,
                4 => KeyCode::Up,
                _ => KeyCode::Char('日'),
            };
            event.with_payload(EventPayload::Key(KeyChord::new(code)))
        }
        _ => event,
    }
}

#[test]
fn random_events_never_break_the_app() {
    let context = Context::new(Platform::Headless, Size::new(800.0, 600.0));
    let mut app = FilesApp::init(&context);
    let mut rng = Rng::new(0x1234_5678_9ABC_DEF0);
    for _ in 0..1_000 {
        let update = app.update_to_tree(random_event(&mut rng), &context);
        assert_eq!(update.tree.validate(), Ok(()));
        assert_eq!(update.effects.validate(), Ok(()));
    }
}

#[test]
fn random_payloads_never_panic_the_broker() {
    let dir = TempDir::new();
    std::fs::write(dir.0.join("alpha.txt"), b"a").unwrap();
    let broker = FilesBroker::with_budget(&dir.0, 8).unwrap();
    let ops = ["fs.list", "fs.read", "", "fs.list\u{0}", "ı"];
    let mut rng = Rng::new(0xDEAD_BEEF_CAFE_F00D);

    for _ in 0..2_000 {
        let op = ops[rng.below(ops.len() as u64) as usize];
        let params = match rng.below(4) {
            0 => format!("{{\"path\":\"{}\"}}", rng.word(50)).into_bytes(),
            1 => format!("{{\"path\":{}}}", rng.next() % 100).into_bytes(),
            _ => rng.bytes(MAX_PARAMS + 64),
        };
        let outcome = broker.call(&CallRequest {
            request: rng.next() as u32,
            op: op.to_owned(),
            params,
        });
        match outcome {
            Outcome::Ok(payload) => {
                serde_json::from_slice::<serde_json::Value>(&payload)
                    .expect("a successful listing is JSON");
            }
            Outcome::Err { .. } => {}
        }
    }
    assert!(broker.audit().len() <= MAX_AUDIT);
}

#[test]
fn random_bytes_never_panic_the_loader() {
    let mut rng = Rng::new(0x0F1E_2D3C_4B5A_6978);
    for _ in 0..64 {
        let bytes = rng.bytes(4_096);
        let _ = WasmHost::from_bytes(&bytes);
    }
}

#[test]
fn mutated_components_are_rejected_cleanly() {
    let Ok(path) = std::env::var("TARACEA_DEMO_WASM") else {
        eprintln!("TARACEA_DEMO_WASM is unset; skipping");
        return;
    };
    let valid = std::fs::read(path).expect("read TARACEA_DEMO_WASM");
    let mut rng = Rng::new(0x5EED_5EED_5EED_5EED);
    for _ in 0..32 {
        let mut bytes = valid.clone();
        for _ in 0..4 {
            let index = rng.below(bytes.len() as u64) as usize;
            bytes[index] ^= (rng.next() & 0xff) as u8;
        }
        let _ = WasmHost::from_bytes(&bytes);
    }
}
