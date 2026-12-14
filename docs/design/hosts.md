# Hosts

> Normative interface: [`docs/contracts/host.md`](../contracts/host.md).

A host is a trusted client that interprets the tree for one medium. It embeds no
app logic and does not read the app's source.

## The host contract

For every primitive a host implements:

- create, update and remove a widget from a node;
- apply props and the resolved theme;
- map platform input to normalized events;
- own focus, scrolling, selection and IME composition;
- execute effects and return results as events;
- enforce host features and limits;
- reject unknown kinds with an explicit error.

The same scripted app runs against every host, and the host emits a trace of
primitive commands. The trace is compared in CI; drift is a diff.

## Terminal (`tui`)

The first host, and the one that keeps the abstraction honest.

- **Input**: `crossterm` events mapped to semantic events; portable key chords;
  mouse only when the host feature is enabled.
- **Output**: a cell renderer. `ratatui`'s buffer/backend may be reused, but
  Taracea owns widget semantics and snapping. Text is truncated with ellipsis;
  images degrade to alt text.
- **Color**: truecolor when `COLORTERM` says so, 256 otherwise, 16 as a floor,
  mono as a profile.
- **Focus**: visible focus ring in cells; Tab order derived from the tree;
  the status line carries the active role and label.
- **Clipboard**: OSC 52 where supported; otherwise an explicit unsupported
  host feature.
- **Screens**: alternate screen, raw mode and panic hook restore the terminal.
- **Tests**: ANSI cell snapshots plus the shared trace.

Performance budget: a 200×60 frame in one pass, no per-cell allocation in the hot
loop.

## Web (`web`)

- **Artifact**: the Rust core compiled to a WebAssembly component. The web host
  uses `jco` to generate JS bindings. A plain `wasm-bindgen` module is not part
  of the V1 contract; if it is ever supported, it is a separate profile (OI-44).
- **Render**: a DOM mirror of the tree, absolutely positioned from the computed
  rectangles. Text lives in real elements for selection and accessibility.
- **Accessibility**: ARIA from `role`, `label` and state. The semantic tree is the
  source of truth; no parallel a11y model.
- **Text input**: a hidden input or textarea overlay for IME and composition; the
  app receives `change` and `submit`, never composition internals unless asked.
- **Layout**: metrics from `canvas.measureText`; the shared engine computes
  geometry; CSS does not lay out the app.
- **Runtime**: the app runs in a Worker when the embedder wants isolation; the
  host owns the main thread and the DOM.
- **Tests**: Playwright DOM snapshots, axe for accessibility, the shared trace.

## Desktop (`desktop`)

V1 is a native shell around the web renderer, not a new renderer:

- **Window**: `winit` + `wry`; the same DOM renderer inside a WebView.
- **Native shell**: menus, native dialogs, tray, drag and drop, deep links,
  single-instance handling and file associations.
- **Runtime**: wasmtime for the sandboxed mode, or a native link for the
  embedded mode.
- **Tests**: the web suite plus shell integration tests for menus, dialogs and
  drag and drop.

A native GPU host is a later, additive target:

- `winit` + `vello` for drawing, `parley`/`skrifa` for text, `accesskit` for the
  accessibility tree, and the same `taracea-layout` geometry.
- It must pass the same primitive and geometry suites before it ships.

## Headless (`headless`)

The test host, and the reason the other hosts can be trusted:

- consumes the tree and emits a deterministic draw command list;
- no TTY, no browser, no window system;
- used by the conformance kit, golden trees, effect scripts and fuzzing.

## Capability matrix

| Capability | Web | Desktop | TUI |
| --- | --- | --- | --- |
| hover | yes | yes | no |
| pointer | yes | yes | no |
| images | yes | yes | no |
| animation | yes | yes | no |
| clipboard | yes | yes | yes (OSC 52) |
| dialogs | yes | yes | no |
| native menus | no | yes | no |
| tray / DnD / deep links | no | yes | no |
| screen reader tree | ARIA | ARIA (accesskit later) | no |

## Degradation rules

A host must document, per primitive, what it does when it cannot do the ideal
thing:

| Situation | Rule |
| --- | --- |
| Unknown kind | reject the tree; never ignore |
| Image without image support | render alt text or a placeholder |
| Animation without animation support | render the final state |
| Hover/pointer without the feature | do not emit the event |
| Dialog without the feature | inline the dialog content, or fail the effect |
| Text too wide | ellipsis; wrap only where allowed |
| Interactive target smaller than a cell | grow to one cell |

Silent degradation is a conformance failure.
