# Reference: Telar

Telar is the closest prior art to Taracea: a Rust UI framework with a
self-contained renderer and targets for desktop, terminal and web. It is a
reference for architecture, not a dependency and not a template.

Review date: 2026-12-13. Numbers below come from the repository at that date and
will age.

## What it is

- Repository: <https://github.com/AdrielGBM/telar>
- Crates: <https://crates.io/crates/telar> · docs: <https://docs.rs/telar>
- Version `0.2.3`, MIT OR Apache-2.0, Rust 1.95, edition 2024.
- Components are written in `.rsx`, an indentation-based template that compiles
  to Rust at build time.
- Targets: desktop, terminal, `web-dom`, `web` (WebGPU), Android and headless.
- It draws every pixel itself: no webview, no native widget toolkit.

## Maturity

Two different curves:

| Dimension | Signal |
| --- | --- |
| Engineering | 58 crates, ~339k lines across 1,480 `.rs` files, ~5,700 tests, 25 design docs, CI with browser drivers, per-target dependency accounting |
| Product | 1 star, 0 forks, 0 open issues, 1 contributor, ~450 downloads, APIs explicitly moving before `1.0` |

The engineering is serious; the adoption and the bus factor are not. It is an
alpha with a strong architecture, not a foundation to bet a product on.

## Architecture worth studying

- **Shared layout**: `crates/layout/layout-core` is flexbox and grid over taffy,
  with logical `start`/`end` resolved against direction. Hosts supply text
  measurement.
- **Wire**: `crates/wire/wire-core` defines the byte spelling of every value that
  crosses the host/guest boundary, with explicit tags, a `WIRE_VERSION` and
  golden tests. Display lists travel as bytes; nothing owned crosses.
- **Embed contract**: `crates/embed/telar-embed` hosts a separately loaded guest
  with its own allocator and runtime, and composites its draw list into the host
  frame. Focus, IME and accessibility are forwarded through the contract.
- **Platform adapters**: one crate per medium (`platform-tui`, `platform-web`,
  `platform-desktop`, `platform-winit`, `platform-android`, `platform-accesskit`)
  with a shared `platform-core`.
- **Tooling**: parser, transpiler, analyzer, diagnostics, project generator and
  `cargo-telar`, all in the workspace.

## What we borrow

Ideas, not code:

1. **One versioned contract, no shared pointers.** Telar uses a byte wire; Taracea
   evaluated it and chose typed WIT. We keep the discipline — one schema, bounded
   payloads, fail closed — not the byte spelling.
2. **Shared layout over taffy with host metrics.** It validates the bet.
3. **A platform crate per medium.** Our hosts are separate crates with a shared
   core, not feature soup in one binary.
4. **Focus, IME and accessibility forwarded through the contract**, not
   reimplemented per host.
5. **Golden tests and per-target dependency accounting.** Their `docs/targets.md`
   counts the dependency graph per target; we should publish the same table.
6. **Conformance as the product.** Their test volume is the reason a single
   maintainer can move fast; ours should be the same from Phase 1.

## Where we differ

| Telar | Taracea |
| --- | --- |
| Native-first; guests are `dlopen`ed dylibs with a `repr(C)` contract | WebAssembly is the universal artifact; native link is an optional mode with the same contract |
| `.rsx` template language compiled by a custom transpiler | Plain Rust builder is the contract; a macro may add sugar later |
| Desktop, terminal, web, Android and headless from the start | Terminal first, then web, then desktop; Android is out of scope |
| Owns the whole widget set and renderers (wgpu, software, DOM) | Owns the primitive contract and the shared geometry; the desktop V1 reuses the web renderer |
| Trusted guests in-process | Untrusted app by default in platform mode, with capabilities and limits |

The strategic difference is the trust boundary: Telar is a framework for trusted
apps; Taracea is designed to also host untrusted ones, which is why the ABI is a
wasm component and not a C table.

## What not to copy

- **Scope.** A full widget set, a template language and five renderers is more
  than one team can maintain without adoption. Taracea ships a narrow V1.
- **Bus factor.** One contributor, one star and no second owner is the main risk
  in Telar's shape. Taracea records decisions and shares ownership from day one.
- **DSL-first.** A template language is a second compiler; the Rust builder
  stays the source of truth until there is evidence it is not enough.

## Links

- Targets and dependency accounting: <https://github.com/AdrielGBM/telar/blob/main/docs/targets.md>
- Layout engine: <https://github.com/AdrielGBM/telar/tree/main/crates/layout>
- Wire format: <https://github.com/AdrielGBM/telar/tree/main/crates/wire>
- Embed contract: <https://github.com/AdrielGBM/telar/tree/main/crates/embed>
