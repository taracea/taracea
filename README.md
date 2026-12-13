# Taracea

[![crates.io](https://img.shields.io/crates/v/taracea.svg)](https://crates.io/crates/taracea)
[![docs.rs](https://img.shields.io/docsrs/taracea)](https://docs.rs/taracea)
[![ci](https://github.com/taracea/taracea/actions/workflows/ci.yaml/badge.svg)](https://github.com/taracea/taracea/actions/workflows/ci.yaml)
[![license](https://img.shields.io/crates/l/taracea.svg)](#license)

**A cross-platform UI framework for systems tools.** Write the interface once in
Rust; render it in a terminal, a desktop window and a browser. One semantic tree,
one shared geometry, three media.

> Status: `0.0.1` — the skeleton. The name, the tree, the layout engine and the
> wire format exist and are tested; the hosts are next. APIs will move before
> `1.0`.

## Why

Systems tools are usually written twice: a CLI/TUI for operators and a web panel
for everyone else. The two drift, and the terminal becomes the second-class
citizen. Taracea treats the terminal as a first-class target, not a fallback.

- **The app produces data, not drawing.** `view(state) -> Element` builds a flat
  semantic tree. The app never paints, measures text or touches a widget.
- **One geometry, three resolutions.** A shared layout engine computes boxes;
  hosts snap them to pixels or to terminal cells. Hosts cannot disagree about
  order, proportions or wrapping.
- **Semantic props, no colors.** `grow`, `padding`, `gap`, `role`, `variant`.
  The host resolves the theme; the app cannot hardcode a platform.
- **The wire is a contract.** Trees cross the sandbox as versioned, bounded
  bytes. A host rejects what it cannot validate instead of guessing.

```
app (Rust)                      host (trusted)
  view(state) -> Element  ──►   layout (shared)  ──►  cells  (TUI)
  update(event) -> Effects      theme · focus         pixels (desktop)
        │                       a11y · effects        DOM    (web)
        └── taracea:ui@1 (versioned bytes)
```

## A view

```rust
use taracea::prelude::*;

struct Files {
    path: String,
    entries: Vec<String>,
}

fn view(state: &Files) -> Element {
    Column::new()
        .padding(4.0)
        .gap(2.0)
        .child(Text::heading(format!("Files — {}", state.path)))
        .child(
            Column::new()
                .gap(1.0)
                .children(state.entries.iter().map(|entry| Text::new(entry.as_str()))),
        )
        .child(
            Row::new()
                .gap(2.0)
                .child(Button::new("Up"))
                .child(Spacer::new())
                .child(Button::new("Refresh")),
        )
}
```

## Targets

| Target | Renderer | Layout provider | Status |
| --- | --- | --- | --- |
| `tui` | terminal cells | shared engine | planned |
| `desktop` | native shell + DOM | shared engine | planned |
| `web` | DOM + ARIA | shared engine | planned |
| `headless` | draw commands | shared engine | used by tests |

The shared engine lives in `taracea-layout` and compiles natively and to
WebAssembly, so a browser host runs the same geometry as the native hosts.

## Crates

| Crate | What it is |
| --- | --- |
| `taracea` | the facade: core, layout and wire in one import |
| `taracea-core` | tree, events, effects, the `App` contract |
| `taracea-layout` | shared flex layout and per-media snapping |
| `taracea-abi` | versioned wire format, limits and validation |

## Build

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo doc --workspace --no-deps
```

## Documentation

- [docs/adr/0001-naming.md](docs/adr/0001-naming.md) — why the project is called Taracea.
- [docs/design](docs/design) — architecture notes, as they are written.

## License

MIT OR Apache-2.0. See [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).
