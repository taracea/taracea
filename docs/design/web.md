# Web host

> Normative interface: [`docs/contracts/host.md`](../contracts/host.md). The
> crates are `taracea-host-web` and `taracea-host-web-wasm`.

The web host turns the same semantic tree and shared geometry into a DOM mirror.
The app and the host both run in the browser as WebAssembly components; `jco`
provides the JavaScript bindings. The network is used only for the embedder's
`call` operations, never for focus, editing, scrolling or rendering.

## Test server

The preview server is a static host plus a demo broker. It binds
`0.0.0.0:5180` by default.

```sh
scripts/build-web.sh
cargo run -p taracea-demo-host --bin taracea-files-web -- /path/to/dir
```

`scripts/build-web.sh` builds two components and transpiles them with
`jco@1.43.0`:

- `taracea-files`: the `FilesApp` guest (`init`/`dispatch`).
- `taracea-host-web-wasm`: the DOM host, exporting `taracea:web/host@0.1.0`.

The generated bindings live in `apps/demo-host/web/generated` and are ignored by
git. The server only serves them and exposes `POST /api/call` for the demo
`fs.list` broker; `GET /api/audit` returns the broker's recent calls.
`TARACEA_WEB_ADDR` and `TARACEA_WEB_GENERATED` override the address and the
generated directory.

`bun scripts/smoke-web.mjs` exercises the transpiled app and host without a
browser: mount, refresh, navigate and filter through the same event loop the
client uses.

## Components

### App

The app is the normal `taracea:app/guest@1` component. It imports only the types
interface and exports:

```wit
init: func(context: context) -> result<update, string>;
dispatch: func(context: context, event: event) -> result<update, string>;
```

`jco transpile` turns it into an ES module with `init` and `dispatch`.

### Host

The host component imports `taracea:app/types@1.0.0` and exports
`taracea:web/host@0.1.0`:

```wit
make-context: func(viewport: size, theme: theme, color: color-profile) -> context;
mount: func(update: update, context: context) -> result<step, string>;
apply: func(update: update) -> result<step, string>;
key: func(input: key-input) -> step;
pointer: func(x: f32, y: f32) -> step;
click: func(x: f32, y: f32) -> step;
wheel: func(x: f32, y: f32, lines: s32) -> step;
resize: func(viewport: size) -> result<step, string>;
current: func() -> frame;
context-event: func() -> event;
result-event: func(input: result-input) -> event;
```

`step` is `{ frame, events }`. The host owns focus, edit state, scroll offsets,
hit testing and the command trace. `frame` carries the resolved palette, focus,
caret and the pre-order nodes with their snapped pixel rectangles and broken
lines. `Kind` and `Role` stay typed; the JavaScript renderer sees strings such as
`"button"` and `"row"`.

## Runtime flow

```text
host.makeContext(viewport, theme, color) -> context
host.setMetrics(metrics)                  -> measured text
app.init(context)                         -> update
host.mount(update, context)               -> step

input -> host.key/click/pointer/wheel     -> step.events
          each event -> app.dispatch      -> update
          host.apply(update)              -> step.frame
```

The host applies `focus` and `scroll_to` effects itself. The JavaScript embedder
executes `call` effects:

```text
effect.call -> embedder broker -> host.resultEvent -> app.dispatch
```

That is the only bridge that may cross the network. The framework does not know
whether the embedder uses HTTP, the File System Access API, IPC or a domain API;
the demo server's `/api/call` is a placeholder for Anthracite's operation
transport.

## Threading

By default both wasm components and the whole `dispatch` → `apply` loop run in a
module worker (`web/worker.js` and `web/engine.js`). The main thread only measures
text, renders frames, forwards input and runs the broker `fetch`.

- One command at a time: the engine serializes commands, so frames arrive in
  order and `window.taracea.frame` is always the last committed one.
- `worker.js` imports the engine with a dynamic `import()`; Chromium does not
  finish evaluating a worker whose static import graph contains the top-level
  await that the generated bindings use to instantiate wasm.
- `?inline` runs the same engine on the main thread for debugging; it is covered
  by the browser tests too, so both paths stay equal.
- Frames are plain structured-cloned objects; nothing DOM-related crosses the
  boundary.

## DOM renderer

`apps/demo-host/web/app.js` imports the two generated modules:

```js
import { init, dispatch } from "./generated/app/files.js";
import { host } from "./generated/host/host.js";
```

Each frame node becomes an absolutely positioned `div` nested under its parent,
so a scroll container with `clips` clips its descendants with CSS overflow. Text
lines are real elements at the shared snapped positions. The palette is applied
as CSS variables, the focus ring uses the `focus` token, and a focused textbox
gets a caret at the host-provided position. ARIA comes from role, label and
state, and the stage exposes `aria-activedescendant`.

Scroll offsets arrive in the frame already applied to rectangles, lines, caret and
selection; `Shift`+wheel sends `wheel-h`, which the host resolves like any other
wheel against the nearest scroll container.

The stage keeps DOM focus and maps keys and pointer input to host calls. Hover is
applied locally from the DOM target so it does not wait for a frame. Renders are
coalesced with `requestAnimationFrame`.

## Parity

Phase 4 exits when the same app produces the same semantics on both hosts.
`apps/demo-host/tests/parity.rs` mounts `FilesApp` on `TuiHost` and on
`WebHost`, sends the same script of normalized events and portable chords, and
compares the projection from `taracea-conformance::semantic` after every step:
the golden tree (roles, labels, props, state, keys and order), the host-owned
focus and the effect list. Geometry is excluded because the cell and pixel
snaps legitimately differ. A `HeadlessHost` receives the same routed events and
must match the tree and effects, which shows the app-to-tree path does not
depend on the rendering medium.

The script covers refresh through a chord, tab order, typing into the filter,
opening a directory through `fs.list`, going back, refreshing from the button
and clearing the filter. Key routing is compared too: both hosts must return the
same events for the same chord. The native app always runs; setting
`TARACEA_FILES_WASM` also runs the sandboxed component twice (one instance per
host), which is what CI does after building `files.wasm`.

```sh
cargo test -p taracea-demo-host --test parity
TARACEA_FILES_WASM=$PWD/files.wasm cargo test -p taracea-demo-host --test parity
```

## Text input and IME

The host owns the textbox value and the caret. The browser still needs a real
editable element to run an input method, so the page has one hidden `input`
(`#ime`) that takes DOM focus whenever the host focuses a textbox. `render`
positions it at the host caret, so the IME candidate window opens next to the
text, and `preventScroll` keeps the page still.

- `compositionstart` snapshots the host edit state.
- `compositionupdate(data)` replaces the in-progress text with `data` and emits a
  `change` event, so the frame shows the pre-edit text live.
- `compositionend(data)` commits `data`, clears the snapshot and keeps the caret
  after the composed text.
- Key events with `isComposing` are ignored, so committing with Enter does not
  also submit.

The host side is `WebHost::composition_start/update/end`, exposed through
`taracea:web/host@0.1.0` as `composition-start`, `composition-update` and
`composition-end`. A composition is replaced, never appended: `にほん` followed
by `日本` leaves `日本`. There is still no selection or multi-line edit model;
both wait for the selection slice.

## Selection and clipboard

The host owns text selection: `Shift`+arrows/`Home`/`End`, `Ctrl+A`, `Ctrl+C`,
`Ctrl+X`, `Ctrl+V` and `Escape` are handled in the host or the client. The frame
carries `selection { node, start, end, text, rects }`; the renderer draws the
host-provided rectangles under the text, so JavaScript never measures or infers
the selection.

- Copy: the host consumes `Ctrl+C`; the client writes `frame.selection.text` with
  `navigator.clipboard.writeText`.
- Cut: the client reads the current selection text, asks the host to delete it
  (`cut`) and then writes the saved text.
- Paste: the client reads `navigator.clipboard.readText()`, and the host inserts
  it as a single `change` (line breaks become spaces, 1 MiB cap).
- A denied clipboard permission is logged as an embedder concern.

## Text metrics

The host owns layout, but only the browser can shape text. At boot the client
measures the same computed font the DOM renders with using `canvas.measureText`:
per-character advances for U+0020–U+02FF, the cell width from `0`, and the font
box (`fontBoundingBoxAscent/Descent`) with the CSS line height. It sends that
table once through `set-metrics` before `mount`.

- `MeasuredMetrics` sums the per-character advances of each grapheme cluster and
  uses the measured baseline and line box.
- Characters outside the table fall back to the deterministic rule (Unicode
  display width times the cell width), so a proportional font, a missing font or
  a Node smoke run still lay out.
- When `document.fonts.ready` resolves, the client measures again and relayouts
  through `resize`, so a late webfont does not leave stale geometry.
- The palette and snapping are unchanged: the measured box is snapped to whole
  pixels like any other geometry.

Limits: summing per-character advances ignores kerning and ligatures, and
scripts outside the measured range still use the cell fallback. Run-based
shaping belongs with real shaping (parley) in the desktop slice.

## Calls in the browser

`call` effects run in the worker with a timeout (8 s by default;
`?call-timeout=500` overrides it for tests). A slow embedder produces
`Outcome::Err(Timeout)` and the app's own `timeout:` status instead of blocking
forever. `window.taracea.command("cancel-pending")` aborts every in-flight call
and delivers `cancelled`; the fetch is aborted, so a late response is ignored.
While a call is in flight the worker pushes an interim frame, so the app's
loading state (for example "Loading…") renders before the answer arrives.

## Browser tests

`apps/demo-host/web/e2e` holds the Playwright and axe suite. The caller starts
the preview server, so the broker root is under its control; CI serves an empty
directory to keep the snapshot deterministic.

- **Mirror**: every `[data-id]` element under `#stage` is compared with the host
  frame: order, kind, role, accessible name, selected/checked/expanded state and
  the text lines. `aria-activedescendant` and the focus class must point at the
  focused node. The same check runs after a Tab and after typing.
- **Snapshot**: `toMatchAriaSnapshot` records the role/name tree, not pixels.
  Boxes and fonts differ per platform; the semantics must not.
- **axe**: `@axe-core/playwright` scans `#stage` and fails on any violation.

```sh
# system browser, no download
cd apps/demo-host/web/e2e && bun install
TARACEA_BROWSER=/usr/bin/chromium-browser bun run test
# update the committed aria snapshot
TARACEA_BROWSER=/usr/bin/chromium-browser bun run update
```

CI uses the Chrome that the runner already ships (`TARACEA_CHANNEL=chrome`).
Locally `TARACEA_BROWSER` points at a system browser.

## Performance

- No UI event crosses the network. The busiest path is a wasm call plus a DOM
  commit.
- The host skips any update whose tree, focus and effects are unchanged. Ignored
  keys and pointer moves cost a hit test, not a layout pass.
- A revision in each frame lets the renderer skip unchanged states.
- In a Node smoke run on the reference machine, 1000 pointer calls took ~140 ms
  and 200 text edits ~1.7 ms each, with the app and host compiled in release.

## Debugging

The main thread exposes the live frame and the transport for the DevTools
console:

```js
taracea.frame        // last committed frame
taracea.dump()       // pretty-print it
taracea.command      // send {cmd, payload} to the worker (or inline engine)
taracea.booted       // promise that settles after the initial listing
taracea.callTimeout  // broker timeout in milliseconds
taracea.transport    // worker or inline engine
taracea.metrics      // text metrics measured on the main thread
taracea.mode         // "worker" or "inline"
```

The worker console (Sources → worker) has the app, host and context. For inline
debugging open `/?inline` and use `taracea.transport.engine.host` and
`taracea.transport.engine.context`.

Browser tooling:

- **Sources → wasm**: the generated `files.core.wasm` and `host.core.wasm` are
  loaded by `WebAssembly.instantiate`. DevTools can disassemble them and set
  instruction breakpoints. Set a JS breakpoint in `host.js` or `files.js` to
  inspect the values crossing the component boundary.
- **Network**: filter by `wasm` to confirm both core modules load with
  `application/wasm`; the only other request during normal use is `/api/call`.
- **Console**: `taracea.dump()` prints the frame; call `taracea.host.click(...)`
  or `taracea.dispatch(...)` manually to reproduce a path.
- **Build with debug info**: `scripts/build-web.sh --debug` builds the two
  components without `--release`/strip. The core modules keep function names and
  debug sections where the toolchain preserves them; DevTools then shows more
  than raw instruction offsets, and the files are much larger.
- **jco tracing**: run `jco transpile` manually with `--tracing` for entry/exit
  logs, or `--runtime-profile debug` plus `JCO_DEBUG=1` for runtime diagnostics.
  `--no-component-error-wrapping` surfaces result errors directly.

Offline inspection:

```sh
wasm-tools component wit target/taracea-web-host.component.wasm
wasm-tools print target/taracea-web-host.component.wasm | head
wasm-tools print apps/demo-host/web/generated/host/host.core.wasm | head
wasm-tools validate target/taracea-web-host.component.wasm
```

`wasm-tools print` shows WAT, `component wit` shows the imported/exported
interfaces and `validate` checks the binary. The generated `.d.ts` files in
`web/generated` document the JavaScript shape of every WIT type.

## Tech debt

- **Every DOM node is a `div` with an ARIA role.** This is deliberate in the
  parity slice: the host owns focus, key routing, hit testing, clipping and
  scrolling, and a uniform `div` tree cannot steal focus or add browser
  activation behavior that the TUI does not have. The semantic role, label,
  state and `aria-activedescendant` still expose the tree to assistive
  technology.
  - What it gives up: native button/form behavior, native text selection and
    copy, `input` composition semantics, and some screen-reader affordances that
    come from real elements.
  - When to revisit: after Playwright/axe cover parity, and when the host can
    prove that role-preserving elements (`button`, `h2`, `table`/`tr`/`td`,
    `input`) do not steal focus or diverge from the terminal. Keep the semantic
    tree as the source of truth either way.
  - Not a V1 blocker. The app and the host contracts do not depend on the tag
    name.

## Not in this slice

- dialogs;
- component composition of app + host into one artifact (the current build wires
  the two components in JavaScript to keep the app artifact unchanged).

The renderer is DOM, as the contract requires. JavaScript never computes layout.
