# Design

**Status:** accepted · 2026-12-14 · target: `0.1.0` and later

Taracea is a cross-platform UI framework for systems tools. An app writes its
interface once in Rust; the terminal, a desktop window and a browser render the
same semantic tree with the same geometry. The terminal is a first-class target,
not a fallback.

This directory is the reasoning of record. The normative interfaces live in
[`docs/contracts/`](../contracts/README.md); the naming decision lives in
[`docs/adr/0001-naming.md`](../adr/0001-naming.md). When they disagree, the
contracts win.

## The bet

MAUI shares the UI description and delegates everything else to platform
handlers, so the three products drift: different layout, different focus,
different bugs. Taracea shares geometry too.

One implementation computes the boxes. Hosts only change the resolution: pixels
in a window or a browser, cells in a terminal. The app never paints, never
measures text and never touches a widget.

```
app (Rust)                        host (trusted)
  view(state) -> Tree      ──►     layout (shared)  ──►  cells  (TUI)
  update(event) -> Effects         theme · focus         pixels (desktop)
        │                          a11y · effects        DOM    (web)
        └── taracea:app/guest@1 (typed WIT)
```

## Four principles

1. **The app produces data, not drawing.** `view` returns a flat semantic tree.
   It has no colors, no pixels and no platform handles.
2. **One geometry, three media.** The layout engine is shared and versioned.
   Hosts snap the same boxes to pixels or cells; they cannot disagree about
   order, proportions or wrapping.
3. **The host is an interpreter, not a partner.** It implements primitives,
   normalizes input and executes effects. A host that cannot implement a
   primitive fails explicitly, never degrades silently.
4. **Parity is a test, not a promise.** A conformance kit, golden geometry and a
   host command trace make drift a red CI job.

## Targets

| Target | Renderer | Layout | Status |
| --- | --- | --- | --- |
| `tui` | terminal cells | shared engine | first |
| `web` | DOM + ARIA | shared engine | next |
| `desktop` | native shell + same DOM renderer | shared engine | after web |
| `headless` | draw commands | shared engine | test host |

Desktop V1 reuses the web renderer inside a native shell (`winit` + `wry`). A
native GPU renderer (`vello` + `parley` + `accesskit`) is a later host behind an
ADR, not a requirement for V1.

## Non-goals

- Wrapping GTK, Cocoa or WinUI. The renderer is ours.
- Compiling XAML or adopting a template DSL as the contract. The Rust builder is
  the contract; a macro may add sugar later.
- Pixel parity between a terminal and a retina display. Parity is structural and
  behavioral.
- A dynamic component registry in V1.
- A remote-UI service, thin client or session protocol in the core. That layer
  is the embedder's; Taracea hosts render locally (see [scope.md](scope.md#placement)).
- A visual editor.
- Hot reload with state preservation beyond rebuild-and-reload in V1.

## Reading order

| Document | What it settles |
| --- | --- |
| [scope.md](scope.md) | In/out of scope: UI framework core versus embedder/platform. |
| [contract.md](contract.md) | Overview of the app artifact, trust model and data flow; links to the normative contracts. |
| [contracts/](../contracts/README.md) | Normative ABI, data, goldens, layout and host interfaces. |
| [contracts/review.md](../contracts/review.md) | The guided review tour and the decision still open at each stop. |
| [layout.md](layout.md) | The shared engine, text metrics, snapping and parity. |
| [hosts.md](hosts.md) | The host contract and the terminal, web, desktop and headless hosts. |
| [tui.md](tui.md) | The terminal renderer, focus, key routing, mouse and broker execution in `taracea-host-tui`. |
| [web.md](web.md) | The DOM snapshot host, the `0.0.0.0:5180` preview server and the browser frame. |
| [broker.md](broker.md) | The demo `fs.list` broker, its JSON schema and the sandboxed call test. |
| [files-app.md](files-app.md) | The canonical sample app and what each front must provide. |
| [roadmap.md](roadmap.md) | Phases, exit criteria and status. |
| [risks.md](risks.md) | Risks, mitigations and the decisions still open. |
| [../reference/telar.md](../reference/telar.md) | Prior art: what Telar got right and where Taracea differs. |

## What exists today

- `0.0.1` on [crates.io](https://crates.io/crates/taracea), npm
  (`@taracea/core`) and GitHub. It publishes the ABI identifier and the version;
  it contains no framework.
- `0.1.0` in this repository: `taracea-core`, `taracea-layout`, `taracea-wasm`,
  `taracea-abi`, `taracea-conformance`, `taracea-headless`,
  `taracea-host-core`, `taracea-host-tui`, `taracea-host-web`, the `apps/files`
  component and the `apps/demo-host` embedder. Geometry, snapping, the shared
  command trace, the sandboxed loader, the terminal cell renderer, focus, a real
  `fs.list` broker, a sandboxed terminal session, themed truecolor/256/16/mono
  output, mouse clicks and wheel scrolling are in place. The web preview runs the
  app and the DOM host as wasm components through `jco`; the server only serves
  the bindings and the demo broker.
- The `scaffold` branch holds an early, compiling skeleton: a semantic tree,
  events, effects, a taffy-based layout engine and a byte codec. It will be
  rewritten against the contracts: keep the workspace, CI and the taffy layout;
  drop the byte codec and the historical names.
- This design, the contracts, and the naming ADR.

## How this document changes

A change to a decision here is a design change, recorded as an ADR. Additive
details can be edited in place. The ABI package version is immutable: breaking
changes produce a new `taracea:app/component@N`.
