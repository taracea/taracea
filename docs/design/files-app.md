# The files app

`FilesApp` is the canonical sample application for every Taracea front. It uses
only the semantic tree, events, effects and the `call` seam; it never touches a
terminal, a DOM node or a filesystem. The same app state and view run in the
terminal today and will run on web and desktop without a port.

## Shape

```
FilesApp (taracea-conformance)
   view   → heading · filter · toolbar · tabs · table · status
   update → navigation, filter, broker results
   call   → fs.list {path}  →  {entries}
```

The embedder owns `fs.list`, its JSON schema and the root policy; see
[broker.md](broker.md). The app owns the path, the entries, the filter, the
selected tab and the in-flight request.

## Actions

| Action | Constant | Behavior |
| --- | --- | --- |
| Refresh | `FILES_REFRESH` | calls `fs.list` for the current path |
| Up | `FILES_UP` | moves to the parent path and refreshes |
| Open row | `FILES_OPEN` | a directory navigates and refreshes; a file is selected |
| Local / Remote | `FILES_TAB_LOCAL` / `FILES_TAB_REMOTE` | tab state; remote is a placeholder |
| Filter | `FILES_FILTER` | local filter; never calls the broker |

A row is a focusable `row` with an action and a key equal to its visible index.
Activation echoes that key, so the app does not parse the display text. Pressing
`Backspace` outside a text input also goes up.

The path is always relative to the broker root. `.` is the root; `logs` and
`logs/2026` are descendants. `Up` from the root is a no-op.

## What each front must provide

The app is already portable; the hosts differ in how they expose the same
semantics.

| Capability | TUI | Web | Desktop |
| --- | --- | --- | --- |
| focus and activation | done | DOM focus + ARIA | same DOM renderer |
| pointer and wheel | click focuses/activates rows; wheel scrolls | DOM pointer events | same |
| table scrolling | host-owned vertical scroll | scroll offsets on the mirrored boxes | same |
| filter editing | host-owned single-line edit | native input + IME | same |
| status line | reserved terminal row | live region | live region |
| broker | `FilesBroker` in `apps/demo-host` | demo `/api/call`; embedder bridge | same bridge |
| sandbox | `taracea-wasm` | app wasm + host wasm + `jco` | wasmtime or native link |

The host must keep the table as a `row`/`cell` semantic subtree. It must not
replace it with a native list widget: the scroll offset, focus ring and command
trace are part of the shared contract.

## Terminal front

Built today:

- `apps/files` exports `FilesApp` as `taracea-files` (wasm component).
- `apps/demo-host` provides `FilesBroker`, a non-interactive smoke run, the
  native `taracea-files-tui` binary and the sandboxed `taracea-files-wasm-tui`
  binary. `WasmApp` in `taracea-wasm` adapts a component instance to the host
`App` contract.
- Tests cover native call execution, navigation into a directory, going up,
  long-listing scroll, typing in the filter, clicking a row with the mouse, and
  the sandboxed component running through the TUI host.
- The sandboxed test loads the wasm component, mounts it in `TuiHost`, refreshes
  and navigates through the real broker.
- The app names no colors; the host resolves the ten semantic tokens for the
  terminal profile (truecolor, 256, 16 or mono).

```sh
cargo run -p taracea-demo-host --bin taracea-files-tui -- /path/to/dir
cargo run -p taracea-demo-host --bin taracea-files-wasm-tui -- files.wasm /path/to/dir
```

## Web and desktop fronts

These are Phase 4 and 5 work, but the app already fits them:

- **Web**: mirror the semantic tree into absolutely positioned DOM, measure text
  with canvas metrics, map a real `<input>` to the textbox and expose ARIA from
  roles, labels and state. The same `FilesApp` component is the artifact.
- **Desktop**: reuse the web renderer inside `winit` + `wry`; native menus and
  dialogs are shell features, not app events in V1.

The first web slice runs the app and the host in the browser as wasm components:

```sh
scripts/build-web.sh
cargo run -p taracea-demo-host --bin taracea-files-web -- /path/to/dir
```

It serves on `0.0.0.0:5180` and mirrors the frame into DOM. Clicking a row opens
it, the wheel scrolls, and the filter is editable. The app never makes an HTTP
request for input; only `fs.list` goes through the demo `/api/call` broker, which
an embedder such as Anthracite replaces with its own operation transport. The
remaining web work is canvas metrics, a native input for IME, Playwright DOM
snapshots, axe checks and the cross-host parity suite. See [web.md](web.md).

The parity test is the same scripted sequence and the same command trace, not a
screenshot match. Playwright DOM snapshots and ARIA checks arrive with the final
web host.

## Deferred

- the Remote tab and its operation;
- opening a file, previews or editors;
- sorting, breadcrumbs and search history;
- horizontal scrolling and virtualized rows for very large directories;
- selection ranges, clipboard and multi-select;
- asynchronous broker timeouts and cancellation.

Those are sample-app refinements, not contract changes. When they arrive, they
stay inside `FilesApp` or the embedder unless the UI framework genuinely lacks a
primitive.
