# ABI: app ↔ host

This is the only boundary between untrusted app code and a trusted host. It has
two calls, two trust modes and one versioned data contract.

## Artifact

A Taracea app is a WebAssembly component whose world is
`taracea:app/component@1`, or the same Rust crate linked natively in embedded
mode.

```text
app/
  Cargo.toml
  src/lib.rs        # state, view, update
  app.wasm          # component, built by `cargo taracea build`
```

The component exports exactly the two functions in
[`taracea-ui.wit`](taracea-ui.wit). The shape is fixed — one initial call and one
call per event — while the export names are still under TN.2 in the naming pass:

```wit
export init: func(context: list<u8>) -> result<list<u8>, string>;
export dispatch: func(context: list<u8>, event: list<u8>) -> result<list<u8>, string>;
```

- `init` returns the first encoded `Update` (`tree`, `effects`). It is called
  exactly once per instance.
- `dispatch` receives the current [`Context`](data.md#context) and one encoded
  [`Event`](data.md#events), and returns the next `Update`.

The bodies are bytes, not WIT records. [wire.md](wire.md) is normative for their
spelling; [data.md](data.md) is normative for their meaning.

The component world is the ABI identifier. The host validates the world and its
version at instantiation; there is no second declaration in an app manifest.

## Why bytes and not typed WIT

A typed WIT world would put the tree, events and effects in the component model
and let `wit-bindgen`, wasmtime and `jco` generate both sides. It is the obvious
choice for a wasm-only framework.

Taracea has two runtime modes, and a byte contract keeps them one contract:

- Native link cannot use the canonical ABI for a same-process call; it would
  either bypass the WIT types or pay a serialization pass. A byte codec is the
  same function in both modes.
- The boundary must be bounded and fail closed before allocation. A decoder that
  reads a counted list from an untrusted frame is the place to enforce limits.
- The same bytes are the golden format for the conformance kit, the inspector
  and the fuzzer.

The cost is real: the schema is not introspectable from the component type, and
every field needs a hand-written encoder and decoder. [data.md](data.md),
[wire.md](wire.md) and the golden suite are the mitigation. A typed WIT surface
can exist later as a generated adapter; it does not replace this contract without
an ADR.

## Lifecycle

```text
load artifact
  → validate the component world and version
  → instantiate
  → init(context) → mount tree, execute effects
  → dispatch(context, event) → patch tree, execute effects
  → … until the host closes the app, or a fatal error unloads it
```

Rules:

- The host MUST NOT call `dispatch` before `init`.
- The host MUST call at most one of `init` or `dispatch` at a time per instance.
  An app instance is single-threaded; concurrency is one instance per task.
- The host MUST validate the component world `taracea:app/component@1` before
  `init`. A different world, a different major or a malformed component is fatal.
- The host MUST mount a tree only after validating it completely. A tree that
  fails validation is never partially rendered.
- The host MAY drop an instance at any time. App state is not durable; durable
  state lives behind operations.
- Calls MUST NOT re-enter the host. The app returns effects; it never calls back
  into the host during `init` or `dispatch`.

## Trust modes

| Mode | Runtime | Isolation | Use |
| --- | --- | --- | --- |
| Sandboxed | wasmtime, or the browser runtime | capability + limits + wasm sandbox | platforms, third-party apps |
| Embedded | native link | process trust; data contract still enforced | first-party product builds |

Both modes use the same context, events, updates, limits and validation. Embedded
mode MAY skip the byte encoding and call the Rust `App` trait directly, but it
MUST apply the same tree validation, limit checks and effect brokering. Isolation
is the only difference; semantics are not.

## Core vs platform

The UI core ends at the component world, the tree, the events, the effects, the
context and the limits. It does **not** own:

- app identity, installation, update or version display;
- capability or operation grants;
- signatures, hashes or bundle verification;
- routing or `navigate` between screens or apps.

Those belong to the **embedder** — the platform or product that loads the app.
The app is still untrusted: the host enforces limits and the embedder enforces
its own policy. A platform profile with a manifest, grants and signed bundles is
a V2 layer, separate from `taracea:app/component@1`; it is not part of this
contract.

An operation is reached through the embedder's broker. The core does not declare
which operations an app may call; the broker decides and returns a `result`
event. A denial is `Err { code: Denied }`, not a tree-level failure.

## Errors

An app returns `err(message)` only when it cannot produce a valid update:

- the input frame violates the contract in a way the host failed to catch;
- an internal invariant is broken;
- the app cannot continue.

The host treats every `err`, trap, out-of-fuel, out-of-memory or execution
timeout as **fatal**:

1. record a diagnostic with the message or trap;
2. unload the instance;
3. leave the last valid frame on screen or show an explicit error surface;
4. never render a partial or stale-as-fresh tree.

Effect failures are not app errors. They arrive as [`result`
events](data.md#events) and the app decides what to do. An effect timeout is a
result; an app execution timeout is fatal.

## Determinism and purity

For the same state, context and event, `init` and `dispatch` MUST be
deterministic and MUST return byte-identical updates.

The app MUST NOT:

- read a clock, a random source, the filesystem, the network or environment
  variables;
- spawn threads or retain work across calls;
- depend on allocation addresses or hash-map iteration order;
- call the host directly.

Time, randomness and I/O are effects. A host MAY replay a script and compare the
bytes as a conformance test.

## Ownership

- The host owns the buffers it passes in for the duration of the call.
- The app MUST NOT retain an input buffer after the call returns.
- The app owns the update it returns; the host copies or consumes it before the
  next call. The component model copies; native link passes an owned `Vec<u8>`.
- No pointer, handle or reference crosses the boundary. There is no shared
  mutable state.

## Limits

The host enforces, before decoding or instantiating:

| Limit | Default | Enforced by |
| --- | --- | --- |
| frame size | 1 MiB | host before decode |
| nodes per tree | 4096 | decoder |
| depth | 64 | decoder |
| children per node | 4096 | decoder |
| string length | 64 KiB | decoder |
| effects per update | 256 | decoder |
| wasm memory | host-configured | runtime |
| fuel / epoch | host-configured | runtime |

A host MAY lower a limit; it MUST NOT raise the portable maximum without a new
ABI version. Exceeding a limit fails closed.

## Version negotiation

The host checks, in order:

1. the component world is `taracea:app/component@1`;
2. the world's package major is `1`;
3. the frame `WIRE_VERSION` is one the host decodes.

Any mismatch is fatal before `init`. The host MUST NOT guess, coerce or partially
support an unknown version. The component type is authoritative; a separate
manifest string is not part of the contract.

`taracea:app/component@1` is immutable. Additive changes are a new minor and a
new wire version; a host advertises the minors it supports. Breaking changes are
`taracea:app/component@2`.

## Native link

The Rust face of the contract is:

```rust
pub trait App: Sized {
    fn init(context: &Context) -> Self;
    fn view(&self, context: &Context) -> Element;
    fn update(&mut self, event: Event, context: &Context) -> Effects;
}
```

The method names are under TN.4/TN.5 in the naming pass; the split is fixed. The
`taracea` facade generates the component exports from this trait: the `dispatch`
export calls `update`, then `view`, and encodes the `Update`. A native host MAY
call the trait directly; if it does, it is still responsible for:

- validating every tree and effect with the same rules as the decoder;
- enforcing the same limits;
- treating panics as fatal;
- preserving the same event ordering and effect semantics.

The trait is an ergonomic face, not a weaker contract.

## Conformance checklist

- [ ] The component world is `taracea:app/component@1`; a different world or
      major is rejected before `init`.
- [ ] `init` is called exactly once; `dispatch` before `init` is a host bug.
- [ ] The same scripted sequence produces byte-identical updates twice.
- [ ] Every frame is rejected before decode when it exceeds the frame limit.
- [ ] An unknown wire version is rejected.
- [ ] A tree with an unknown kind, role, mask, cycle, orphan or duplicate key is
      rejected whole.
- [ ] `err`, trap, fuel exhaustion and execution timeout unload the instance and
      leave no partial frame.
- [ ] A denied operation returns `Err { code: Denied }`; it does not fail the
      tree.
- [ ] Embedded mode passes the same script and trace as sandboxed mode.
- [ ] Input buffers are not retained across calls (fuzz under a moving
      allocator).
