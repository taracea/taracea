# ABI: app ↔ host

This is the only boundary between untrusted app code and a trusted host. It has
three calls, two trust modes and one versioned data contract.

## Artifact

A Taracea app is a WebAssembly component whose world is `taracea:ui/app@1`, or
the same Rust crate linked natively in embedded mode.

```text
app/
  Cargo.toml
  src/lib.rs        # state, view, update
  app.wasm          # component, built by `cargo taracea build`
```

The component exports exactly the three functions in
[`taracea-ui.wit`](taracea-ui.wit):

```wit
export describe: func() -> result<list<u8>, string>;
export init: func(context: list<u8>) -> result<list<u8>, string>;
export event: func(context: list<u8>, event: list<u8>) -> result<list<u8>, string>;
```

- `describe` returns an encoded [`Manifest`](data.md#manifest). It has no side
  effects and MAY be called more than once; hosts SHOULD cache it by artifact
  hash.
- `init` returns the first encoded `Update` (`tree`, `effects`). It is called
  exactly once per instance.
- `event` receives the current [`Context`](data.md#context) and one encoded
  [`Event`](data.md#events), and returns the next `Update`.

The bodies are bytes, not WIT records. [wire.md](wire.md) is normative for their
spelling; [data.md](data.md) is normative for their meaning.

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
  → validate component and package
  → instantiate
  → describe() → validate manifest → grant capabilities/operations
  → init(context) → mount tree, execute effects
  → event(context, event) → patch tree, execute effects
  → … until the host closes the app, or a fatal error unloads it
```

Rules:

- The host MUST NOT call `event` before `init`.
- The host MUST call at most one of `describe`, `init` or `event` at a time per
  instance. An app instance is single-threaded; concurrency is one instance per
  task.
- The host MUST validate the manifest before `init`. Invalid name, version, ABI,
  capabilities or operations are fatal.
- The host MUST mount a tree only after validating it completely. A tree that
  fails validation is never partially rendered.
- The host MAY drop an instance at any time. App state is not durable; durable
  state lives behind operations.
- Calls MUST NOT re-enter the host. The app returns effects; it never calls back
  into the host during `init` or `event`.

## Trust modes

| Mode | Runtime | Isolation | Use |
| --- | --- | --- | --- |
| Sandboxed | wasmtime, or the browser runtime | capability + limits + wasm sandbox | platforms, third-party apps |
| Embedded | native link | process trust; data contract still enforced | first-party product builds |

Both modes use the same manifest, context, events, updates, limits and
validation. Embedded mode MAY skip the byte encoding and call the Rust `App`
trait directly, but it MUST apply the same tree validation, limit checks and
effect brokering. Isolation is the only difference; semantics are not.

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

For the same state, context and event, `init` and `event` MUST be deterministic
and MUST return byte-identical updates.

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

## Manifest and grants

The manifest is the app's declaration for least privilege:

```text
manifest {
  name, version, abi,
  capabilities: requested host capabilities,
  operations: requested operation names,
}
```

The host validates it and grants a subset:

- `Context.capabilities` contains the granted platform capabilities.
- An operation that is not granted fails its `call` effect with
  `denied`. The app MUST handle that result.
- A capability that is not granted is not advertised in `Context`; effects that
  need it fail or are dropped according to [data.md](data.md#effects).

`describe` is part of the artifact, not a side-channel file: an app is
self-describing, and a host cannot be tricked into running an app under a
different manifest.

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

1. the component package major is `taracea:ui@1`;
2. `Manifest.abi` is `taracea:ui@1`;
3. the frame `WIRE_VERSION` is one the host decodes;
4. the manifest's requested capabilities and operations are known.

Any mismatch is fatal before `init`. The host MUST NOT guess, coerce or partially
support an unknown version.

`taracea:ui@1` is immutable. Additive changes are a new minor and a new wire
version; a host advertises the minors it supports. Breaking changes are
`taracea:ui@2`.

## Native link

The Rust face of the contract is:

```rust
pub trait App: Sized {
    fn describe() -> Manifest;
    fn init(context: &Context) -> Self;
    fn event(&mut self, context: &Context, event: Event) -> Update;
}
```

The `taracea` facade generates the component exports from this trait and provides
the same entry points for a native host. An embedded host MAY call the trait
directly; if it does, it is still responsible for:

- validating every tree and effect with the same rules as the decoder;
- enforcing the same limits and capability grants;
- treating panics as fatal;
- preserving the same event ordering and effect semantics.

The trait is an ergonomic face, not a weaker contract.

## Conformance checklist

- [ ] `describe` before `init`; a malformed manifest is rejected.
- [ ] `init` called exactly once; `event` before `init` is a host bug.
- [ ] The same scripted sequence produces byte-identical updates twice.
- [ ] Every frame is rejected before decode when it exceeds the frame limit.
- [ ] Unknown package major, manifest ABI and wire version are rejected.
- [ ] A tree with an unknown kind, role, mask, cycle, orphan or duplicate key is
      rejected whole.
- [ ] `err`, trap, fuel exhaustion and execution timeout unload the instance and
      leave no partial frame.
- [ ] An ungranted operation yields `denied`; an ungranted capability is absent
      from `Context`.
- [ ] Embedded mode passes the same script and trace as sandboxed mode.
- [ ] Input buffers are not retained across calls (fuzz under a moving
      allocator).
