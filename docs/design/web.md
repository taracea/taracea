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
`fs.list` broker. `TARACEA_WEB_ADDR` and `TARACEA_WEB_GENERATED` override the
address and the generated directory.

`node scripts/smoke-web.mjs` exercises the transpiled app and host without a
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

The stage keeps DOM focus and maps keys and pointer input to host calls. Hover is
applied locally from the DOM target so it does not wait for a frame. Renders are
coalesced with `requestAnimationFrame`.

## Performance

- No UI event crosses the network. The busiest path is a wasm call plus a DOM
  commit.
- The host skips any update whose tree, focus and effects are unchanged. Ignored
  keys and pointer moves cost a hit test, not a layout pass.
- A revision in each frame lets the renderer skip unchanged states.
- In a Node smoke run on the reference machine, 1000 pointer calls took ~140 ms
  and 200 text edits ~1.7 ms each, with the app and host compiled in release.

## Not in this slice

- canvas text metrics instead of the deterministic monospace metrics;
- a native hidden input for IME and composition;
- worker isolation;
- selection, clipboard and dialogs;
- Playwright DOM snapshots and axe checks;
- async call timeouts, cancellation and concurrent-call budgets;
- component composition of app + host into one artifact (the current build wires
  the two components in JavaScript to keep the app artifact unchanged).

The renderer is DOM, as the contract requires. JavaScript never computes layout.
