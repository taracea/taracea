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
  `IXON`/`ISIG` disabled or documented; mouse capture maps clicks, movement and
  the wheel to host-owned hit testing, pointer events and scrolling.
- **Output**: a cell renderer. `ratatui`'s buffer/backend may be reused, but
  Taracea owns widget semantics and snapping. Text is truncated with ellipsis;
  there is no image primitive in V1.
- **Color**: truecolor when `COLORTERM` says so, 256 otherwise, 16 as a floor,
  mono as a profile.
- **Focus**: visible focus ring in cells; Tab order derived from the tree;
  the status line carries the active role and label.
- **Clipboard**: OSC 52 where supported; otherwise an explicit unsupported host
  feature. The app writes; paste is host-owned inside a textbox.
- **Screens**: alternate screen, raw mode and panic hook restore the terminal.
- **Tests**: ANSI cell snapshots plus the shared trace.

Performance budget: a 200×60 frame in one pass, no per-cell allocation in the hot
loop.

The first slice lives in `taracea-host-tui`: a reusable cell buffer, ellipsis
truncation, wide-glyph continuation cells, focus order and keyed focus
preservation, Tab/Enter/Space routing, ANSI frames, a `crossterm` backend with
raw mode and alternate screen, a status line, resize, vertical scrolling,
single-line text editing, the shared command trace, synchronous `call`
execution, themed palettes for truecolor, 256, 16 and mono, and mouse hit
testing with click activation and wheel scrolling. `apps/demo-host`
adds the real `fs.list` broker, the native files-browser binary and a sandboxed
binary that runs the same wasm component through `WasmApp`. Horizontal scroll,
selection/clipboard/IME, asynchronous broker hardening and the web/desktop
fronts are next; see [tui.md](tui.md), [broker.md](broker.md) and
[files-app.md](files-app.md).

## Web (`web`)

The test web server for the browser preview binds `0.0.0.0:5180`.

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

The first slice lives in `taracea-host-web` and `taracea-host-web-wasm`: the app
and the host run in the browser as WebAssembly components transpiled with `jco`.
The host owns focus, editing, scroll, hit testing and pixel geometry; the DOM
mirror exposes ARIA from roles, labels and state. The only network bridge is the
embedder's `call` transport; `apps/demo-host` serves the generated bindings and a
demo `fs.list` endpoint. See [web.md](web.md).

## Desktop (`desktop`)

V1 is a native shell around the web renderer, not a new renderer:

- **Window**: `wry` with the same DOM renderer inside a WebView. On Linux the
  window is a `gtk::Window` with a native menu bar so menus, dialogs and drag
  and drop can use GTK; on macOS and Windows it is `winit` + `wry`.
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

**Status:** V1 shell done. `taracea-host-desktop` opens a WebView over the shared
renderer, and `taracea-files-desktop` serves the same page and broker on an
ephemeral loopback port. On Linux the shell is a GTK window with a native menu
bar (File → Open Folder…, Reload, Quit; Help → About), a native folder chooser,
drag and drop of a directory, and `--open PATH` as the deep link. A loopback
control port makes the instance single: a second process forwards its `--open`
path and exits, and the running one calls the embedder's `on_open` hook and
reloads the page. The embedder points the broker at the new directory
(`FilesBroker::set_root`); shell actions never reach the app.

The desktop demo runs in **sandboxed mode**: `DesktopEngine` loads the same app
component the browser uses into wasmtime (`taracea-wasm`), drives the shared
`taracea-host-web` state and routes `call` effects to the broker (`fs.list`).
The page is only the renderer (`?remote`): it posts commands to `/api/command`
and draws the frame JSON the host returns, so the browser's host-wasm component
is replaced by the native `WebHost`. The native folder dialog is shell-level;
exposing an `open` operation through the broker is embedder policy.

`scripts/smoke-desktop.sh` boots the shell headless (Xvfb plus a session bus) and
passes only when the app has rendered a non-empty frame; the
`desktop_engine` test runs the same component against the broker and asserts the
listing and key dispatch. The `desktop` CI job installs
`libwebkit2gtk-4.1-dev`/GTK/Xvfb/dbus, runs the desktop clippy targets, the
engine test, the smoke script and `scripts/package-desktop.sh`. The crate's
`desktop` feature keeps `wry`/GTK out of the portable CI jobs; the browser-facing
docs remain the source of truth for the renderer.

`scripts/package-desktop.sh [--debug] [OUT]` stages a relocatable directory with
the binary and `taracea-files.component.wasm`; the binary embeds the page assets
and looks for the component next to itself. Environment notes: on musl the final
binary needs dynamic linking (`-C target-feature=-crt-static -L/usr/lib
-L/lib`, applied by the scripts to the bin only). Deferred: tray, the
native-link runtime and native menus on macOS/Windows (the `winit` + `wry`
shell stays there).

## Android (`android`) — backlog

Not implemented. Android would reuse the DOM renderer, `taracea-host-web` and the
desktop engine, but it needs an Android shell (native WebView + JNI bridge, or
`wry` + `tao`), a native command transport in `app.js`, touch scrolling by
pixels, pointer-based caret/selection and Copy/Cut/Paste, IME and insets, a SAF
broker for `fs.list`, deep links and single instance, and a decision on
`Platform::Android` (ABI v2) versus `Platform::Desktop` plus `HostFeatures`.
Blocked in the reference container: Alpine/musl has no supported NDK toolchain
and there is no `/dev/kvm` or emulator. Implement and verify on a glibc runner
with KVM/an emulator or on a real device.

## Headless (`headless`)

The test host, and the reason the other hosts can be trusted:

- consumes the tree and emits the shared command list: create, update, remove,
  bounds, text and paint;
- validates every tree and effect list, then computes the shared geometry;
- no TTY, no browser, no window system;
- used by the conformance kit, golden trees, effect scripts and fuzzing.

## Sandboxed runtime limits

`taracea-wasm` configures wasmtime with fuel, a memory limiter and an execution
deadline (`Resources`: 50 million fuel, 256 MiB and 500 ms per call by default;
all are host-configured). Fuel and the epoch deadline are reset before every
`init` and `dispatch`, so a long session cannot drain the budget one call at a
time. A small ticker thread advances the engine epoch; a guest that never yields
traps as `Resource("execution timed out")`.

A guest `err`, a trap, an out-of-fuel, an out-of-memory or an execution timeout
is fatal and poisons the instance: the store and the component are dropped, the
last valid frame stays on screen and later calls fail with `unloaded`. An invalid
update is fatal too, so no partial tree is ever rendered. `WasmHost::resources`,
`is_poisoned` and `unload_reason` expose the configuration and the diagnostic.

Call-concurrency budgets live in the reference embedder (`CallBudget` in
`docs/design/broker.md`). A fixed-seed fuzz pass (`apps/demo-host/tests/fuzz.rs`)
feeds malformed trees, events, broker payloads and mutated components; every
failure is a typed error, never a panic. Coverage-guided fuzzing remains
optional.

## Host features matrix

| Feature | Web | Desktop | TUI |
| --- | --- | --- | --- |
| hover | yes | yes | yes (mouse capture) |
| pointer | yes | yes | yes (mouse capture) |
| clipboard | yes | yes | maybe (OSC 52) |
| dialogs | yes | yes | no |
| screen reader | ARIA | ARIA (accesskit later) | no |

Native menus, tray, DnD and deep links are host-side shell features; the app does
not receive their events in V1. Images and animation are not V1 primitives.

## Degradation rules

A host must document, per primitive, what it does when it cannot do the ideal
thing:

| Situation | Rule |
| --- | --- |
| Unknown kind | reject the tree; never ignore |
| Hover/pointer without the feature | do not emit the event |
| Dialog without the feature | `Err(NotSupported)`; do not silently inline |
| Text too wide | ellipsis; wrap only where allowed |
| Interactive target smaller than a cell | grow to one cell |

Silent degradation is a conformance failure.
