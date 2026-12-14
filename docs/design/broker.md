# The demo broker

> Normative seam: [`call`](../contracts/data.md#calls) in
> [`docs/contracts/data.md`](../contracts/data.md). The broker itself is
> embedder code, not part of the UI framework.

`call(op, params) -> outcome` is the only platform seam. Taracea defines the
envelope: a correlation id, an opaque operation name, opaque parameter bytes and
an opaque outcome. It does not define operations, grants or payload schemas. The
demo embedder does, in one small crate.

## Split

| Piece | Crate | Owns |
| --- | --- | --- |
| UI core | `taracea-core` | `CallRequest`, `Outcome`, events, effects |
| Host seam | `taracea-host-core` | the `Broker` trait |
| Terminal host | `taracea-host-tui` | executes calls through a broker after a frame |
| Guest app | `apps/files` (`taracea-files`) | the `FilesApp` component |
| Embedder | `apps/demo-host` (`taracea-demo-host`) | `fs.list`, the JSON schema, the root policy |

The guest artifact contains no filesystem code. `args` and `std::fs` live only in
the embedder; the guest only sends bytes.

## `fs.list`

Parameters, UTF-8 JSON:

```json
{"path":"."}
```

`path` is relative to the broker root, or absolute inside it. A missing `path`
means `"."`. The result, UTF-8 JSON:

```json
{
  "path": ".",
  "truncated": false,
  "entries": [
    {"name":"alpha.txt","size":5,"dir":false},
    {"name":"logs","size":0,"dir":true}
  ]
}
```

Entries are sorted by name. `size` is zero for directories. `truncated` is true
when the broker hit its entry cap. The `FilesApp` filter is local and never
calls the broker. Directory rows carry a trailing `/`; activating one sends the
next `fs.list` with a child path, and the Up action sends the parent path. See
[files-app.md](files-app.md).

Failures:

| Case | `ErrorCode` |
| --- | --- |
| unknown operation | `NotFound` |
| malformed parameters, non-string path, non-directory | `Invalid` |
| path resolves outside the root | `Denied` |
| path does not exist | `NotFound` |
| I/O or encoding failure | `Failed` |
| no broker configured | `NotSupported` |

## Policy

- The root is canonicalized at construction.
- Every requested path is canonicalized and checked with `Path::starts_with`,
  so `..`, absolute paths and symlinks cannot leave the root.
- Parameters are capped at 64 KiB and listings at 4096 entries.
- Unknown operations fail closed; there is no fallback resolver.
- The broker never proxies HTTP and has no operation catalog.

This is a demo policy, not a framework rule. A product broker can add grants,
audit logs, timeouts and other operations without touching Taracea.

## Execution

The terminal host executes `call` effects synchronously when it is used with a
broker:

```rust
host.dispatch_with(&mut app, event, &broker)?;       // one event
host.dispatch_key_with(&mut app, chord, &broker)?;   // one chord
```

It delivers the outcome as `Event::result` and lets the app issue another call,
bounded to 32 rounds. Other effects (`focus`, `notify`, `clipboard`, `dialog`,
`schedule`) keep their own paths.

The sandboxed demo uses the same loop over `WasmHost`:

```rust
let update = guest.init(&context)?;
let update = drive_wasm(&mut guest, &context, update, &broker)?;
```

`drive_wasm` executes each `Call`, dispatches the `result` event and returns the
first update with no pending calls. `WasmApp` in `taracea-wasm` wraps that
instance as a host `App`, so `TuiHost::dispatch_with` can drive the component
without a separate call loop.

## Concurrency budget

The demo broker reserves a slot for every call with a non-blocking budget
(`CallBudget`). The default is 32 simultaneous calls; `TARACEA_CALL_BUDGET`
overrides it. When the budget is exhausted the call is refused before touching
the filesystem:

```json
{"code":"denied","message":"call budget exhausted (0 simultaneous calls)"}
```

The refusal is audited like any other denial. The guard releases its slot on
drop, so early returns cannot leak the budget. A product broker can replace the
budget with a queue, but the seam stays synchronous: queueing is embedder policy.

## Audit

The demo broker records every call in a bounded trail (`MAX_AUDIT`, 256 entries):
correlation id, operation, parameter bytes, result bytes and the stable error
code (`None` on success). Denials are auditable without reading logs: an escape
from the root, an unknown operation, invalid parameters or an oversized payload
each leave an entry with `denied`, `not-found` or `invalid`.

```rust
let broker = FilesBroker::new(".")?;
let _ = broker.call(&request);
for entry in broker.audit() {
    println!("{} {} -> {:?}", entry.request, entry.op, entry.code);
}
```

The preview server accepts `request` in `POST /api/call` (so the app's
correlation id reaches the trail) and exposes `GET /api/audit`. CI denies a
traversal call and checks that the entry is recorded.

This is demo code: a product broker can persist the trail, aggregate it, add
grants or reject an operation before it reaches the filesystem.

## Running it

Native app with the real broker:

```sh
cargo run -p taracea-demo-host --bin taracea-files-tui -- /path/to/dir
```

Sandboxed app, same broker and same terminal host:

```sh
cargo run -p taracea-demo-host --bin taracea-files-wasm-tui -- files.wasm /path/to/dir
```

Tab moves focus, `Enter`/`Space` activate, the mouse clicks and scrolls,
`Ctrl+R` refreshes, `Ctrl+Q` quits.

Non-interactive smoke run against the sandboxed component:

```sh
cargo build -p taracea-files --target wasm32-unknown-unknown --release
wasm-tools component new \
  target/wasm32-unknown-unknown/release/taracea_files.wasm -o files.wasm
cargo run -p taracea-demo-host -- files.wasm /path/to/dir
```

The sandboxed integration test is gated by `TARACEA_FILES_WASM`; CI builds the
component and sets it.

## Deferred

- a fully asynchronous broker API and queueing (the browser client times out and
  cancels in-flight fetches, and the demo broker enforces a concurrency budget);
- grants, signatures and operation catalogs (V2 platform profile);
- more operations, such as `fs.read`;
- non-JSON encodings.

Those are Phase 6 hardening or later embedder work. The seam and the demo
encoding are fixed here.
