# Taracea

[![crates.io](https://img.shields.io/crates/v/taracea.svg)](https://crates.io/crates/taracea)
[![npm](https://img.shields.io/npm/v/@taracea/core.svg)](https://www.npmjs.com/package/@taracea/core)
[![docs.rs](https://img.shields.io/docsrs/taracea)](https://docs.rs/taracea)
[![license](https://img.shields.io/crates/l/taracea.svg)](#license)

**A cross-platform UI framework for systems tools.** One Rust core; the same
interface rendered as terminal cells, desktop windows and browser documents.

> Status: `0.0.1` — name-holding release. It publishes the ABI identifier and
> the version. The framework starts landing in `0.1.0`; the three hosts arrive
> through `0.5.0` and V1 follows at `0.7.0` after effects/limits and tooling.
>
> The `0.1.0` line is in progress on `main`: the workspace, `taracea-core`,
> `taracea-conformance`, `taracea-abi` and the demo component exist. The
> published packages remain `0.0.1`.
>
> The published `0.0.1` still reports the historical `taracea:ui@1`; the next
> release moves to `taracea:app/guest@1`.

## Why

Systems tools are usually written twice: a CLI/TUI for operators and a web panel
for everyone else. The two drift, and the terminal becomes second-class. Taracea
treats the terminal as a first-class target, with one geometry shared by every
host: hosts snap the same boxes to pixels or to cells, so they cannot disagree
about order, proportions or wrapping.

The name is *taracea*, the Spanish word for marquetry: inlaying different
materials into a single, precise surface. One surface, three materials.

## Install

```sh
cargo add taracea
npm install @taracea/core
```

No runtime yet; the packages exist to pin the name and the ABI.

## Previews

The repository carries the files app on all current hosts:

```sh
# terminal
cargo run -p taracea-demo-host --bin taracea-files-tui -- .
# sandboxed terminal component
cargo run -p taracea-demo-host --bin taracea-files-wasm-tui -- files.wasm .
# web preview on 0.0.0.0:5180
scripts/build-web.sh
cargo run -p taracea-demo-host --bin taracea-files-web -- .
```

The browser preview runs the app and the DOM host as wasm components; only the
embedder's `call` operations use the demo server. Add `--release` to the server
command if you want the host process optimized as well.

## Roadmap

- `0.1.0` — semantic tree, `App` contract, headless host, golden tests.
- `0.2.0` — shared layout engine and snapping.
- `0.3.0` — terminal host and a minimal operation broker.
- `0.4.0` — web host (DOM + ARIA).
- `0.5.0` — desktop host (native shell + webview).
- `0.6.0` — effects hardening, runtime limits and fuzzing.
- `0.7.0` — `cargo taracea`, inspector and packaging; V1.

## Documentation

- [taracea.github.io](https://taracea.github.io/) — the project site.
- [docs/design](https://github.com/taracea/taracea/blob/main/docs/design/README.md) — the design of record.
- [scope](https://github.com/taracea/taracea/blob/main/docs/design/scope.md) — what belongs to the UI framework and what belongs to the embedder.
- [docs/contracts](https://github.com/taracea/taracea/blob/main/docs/contracts/README.md) — normative ABI, data, goldens, layout and host interfaces.
- [review tour](https://github.com/taracea/taracea/blob/main/docs/contracts/review.md) and [open items](https://github.com/taracea/taracea/blob/main/docs/contracts/open-items.md) — the closed review, stop by stop, and every pending decision with an ID.
- [docs/adr](https://github.com/taracea/taracea/tree/main/docs/adr) — architecture decisions: naming, shared layout, app artifact, desktop strategy, typed WIT ABI.
- [docs/reference/telar.md](https://github.com/taracea/taracea/blob/main/docs/reference/telar.md) — prior art and what we borrow.
- [docs/reference/designer-gist.md](https://github.com/taracea/taracea/blob/main/docs/reference/designer-gist.md) — a C# layout gist compared with the core names.
- [SECURITY.md](https://github.com/taracea/taracea/blob/main/SECURITY.md) — reporting a vulnerability.
- [CONTRIBUTING.md](https://github.com/taracea/taracea/blob/main/CONTRIBUTING.md) — build, test and review rules.

## License

MIT OR Apache-2.0. See [LICENSE-MIT](https://github.com/taracea/taracea/blob/main/LICENSE-MIT) and [LICENSE-APACHE](https://github.com/taracea/taracea/blob/main/LICENSE-APACHE).
