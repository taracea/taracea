# ABI: app ↔ host

This is the only boundary between untrusted app code and a trusted host. It has
two calls, two trust modes and one typed schema.

## Artifact

A Taracea app is a WebAssembly component whose world is
`taracea:app/guest@1`, or the same Rust crate linked natively in embedded
mode.

```text
app/
  Cargo.toml
  src/lib.rs        # state, view, update
  app.wasm          # component, built by `cargo taracea build`
```

The component exports exactly the two functions in
[`taracea-app.wit`](taracea-app.wit):

```wit
export init: func(context: context) -> result<update, string>;
export dispatch: func(context: context, event: event) -> result<update, string>;
```

- `init` returns the first `Update` (`tree`, `effects`). It is called exactly once
  per instance.
- `dispatch` receives the current [`Context`](data.md#context) and one
  [`Event`](data.md#events), and returns the next `Update`.

The WIT interface `types` is the schema. `context`, `tree`, `event`, `effect`,
`update` and the rest are records, variants and flags; `wit-bindgen` and `jco`
generate the Rust and JavaScript bindings. There is no hand-written byte codec
and no `WIRE_VERSION`.

The canonical file is `docs/contracts/taracea-app.wit`. `crates/taracea-abi/wit`
and `crates/taracea-wasm/wit` carry byte-identical copies so each published crate
is self-contained; CI checks all three.

`list<u8>` appears only where the payload is intentionally opaque:

- `call-request.params`: an operation's parameters;
- `outcome.ok`: an operation's result.

Everything else is typed.

## Why typed WIT

The component model already defines a schema language, a canonical ABI and
generated bindings. Using it means:

- one source of truth for the host and the guest, in any language;
- no manual encoder, decoder or tag table to keep in sync;
- native link can use the same generated Rust types as the wasm build;
- the component world version is the only version to negotiate.

The cost is that the host cannot inspect a compact byte frame before expanding
the tree; it validates the typed value and enforces limits after decoding. That
is the same work the byte decoder did, minus the second schema. The canonical ABI
copy is bounded by the instance's memory limit and the host's validation. See
[ADR 0005](../adr/0005-typed-wit.md).

Opaque operation payloads remain `list<u8>` because their schema belongs to the
embedder's broker, not to the UI framework.

## Lifecycle

```text
load artifact
  → validate the component namespace, world and version
  → instantiate
  → init(context) → mount tree, execute effects
  → dispatch(context, event) → patch tree, execute effects
  → … until the host closes the app, or a fatal error unloads it
```

Rules:

- The host MUST NOT call `dispatch` before `init`.
- The host MUST call at most one of `init` or `dispatch` at a time per instance.
  An app instance is single-threaded; concurrency is one instance per task.
- A host MAY run several instances, each serialized. V1 composes one instance per
  screen; split panes or multiple apps in one screen are a host feature, not a
  core contract.
- The host MUST validate the component's imported `taracea:app/types` interface,
  its major and supported minor, and the exported `init`/`dispatch` signatures
  before `init`. A different interface, unknown major or malformed component is
  fatal.
- The host MUST mount a tree only after validating it completely. A tree that
  fails validation is never partially rendered.
- The host MAY drop an instance at any time. App state is not durable; durable
  state lives behind operations.
- Calls MUST NOT re-enter the host. The app returns effects; it never calls back
  into the host during `init` or `dispatch`.

## Trust modes

| Mode | Runtime | Isolation | Use |
| --- | --- | --- | --- |
| Sandboxed | wasmtime, or the browser runtime | host features + limits + wasm sandbox | platforms, third-party apps |
| Embedded | native link | process trust; data contract still enforced | first-party product builds |

Both modes use the same context, events, updates, limits and validation. Embedded
mode MAY call the Rust `App` trait directly, but it MUST apply the same tree
validation, limit checks and effect brokering. Isolation is the only difference;
semantics are not.

## Core vs platform

The UI core ends at the component world, the tree, the events, the effects, the
context and the limits. It does **not** own:

- app identity, installation, update or version display;
- operation grants;
- signatures, hashes or bundle verification;
- routing or `navigate` between screens or apps.

Those belong to the **embedder** — the platform or product that loads the app.
The app is still untrusted: the host enforces limits and the embedder enforces
its own policy. A platform profile with a manifest, grants and signed bundles is
a V2 layer, separate from `taracea:app/guest@1`; it is not part of this
contract.

An operation is reached through the embedder's broker. The core does not declare
which operations an app may call; the broker decides and returns a `result`
event. A denial is `Err { code: denied }`, not a tree-level failure.

## Errors

An app returns `err(message)` only when it cannot produce a valid update:

- the input violates the contract in a way the host failed to catch;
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
deterministic and MUST return equal updates.

The app MUST NOT:

- read a clock, a random source, the filesystem, the network or environment
  variables;
- spawn threads or retain work across calls;
- depend on allocation addresses or hash-map iteration order;
- call the host directly.

Time, randomness and I/O go through effects (`schedule` and `call`). A host MAY
replay a script and compare the generated JSON goldens.

## Ownership

- No pointer, handle or reference crosses the boundary.
- The component model copies values; native link passes owned values.
- The app may keep values it receives; it MUST NOT rely on host memory beyond the
  call.
- The host owns the instance and the runtime; the app owns its state.

## Limits

The host enforces, after the typed value arrives and before mounting:

| Limit | Default | Enforced by |
| --- | --- | --- |
| nodes per tree | 4096 | host validator |
| depth | 64 | host validator |
| children per node | 4096 | host validator |
| string length | 64 KiB per string | host validator |
| effects per update | 256 | host validator |
| wasm memory | host-configured | runtime |
| fuel / epoch | host-configured | runtime |
| concurrent calls per app | host-configured | broker |

A host MAY lower a limit; it MUST NOT raise the portable maximum without a new
ABI version. Exceeding a limit fails closed: the whole update is rejected, never
partially rendered.

## Version negotiation

The host checks, in order:

1. the component imports the `taracea:app/types` interface with major `1`;
2. the interface version is a supported minor of major `1`;
3. the component exports `init` and `dispatch` with the typed signatures.

Any mismatch is fatal before `init`. The host MUST NOT guess, coerce or partially
support an unknown version. The component type is authoritative; there is no
manifest string and no wire version.

`taracea:app/guest@1` names the major-1 ABI family. WIT package versions are
semver, so the concrete package is `taracea:app@1.0.0`. The toolchain may present
the produced component as `root:component` importing
`taracea:app/types@1.0.0`; the `guest` world name is a tooling and ABI-family
label, not a separate runtime check. The host validates the imported interface
and the exported signatures, then compares the interface's major and supported
minor.

`taracea:app/guest@1` is immutable. Additive schema changes are a new minor;
a host advertises the minors it supports. Removing or renaming a type or field,
or changing a variant case, is a new major.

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
export calls `update`, then `view`, and assembles the `Update`. A native host MAY
call the trait directly; if it does, it is still responsible for:

- validating every tree and effect with the same rules as the typed boundary;
- enforcing the same limits;
- treating panics as fatal;
- preserving the same event ordering and effect semantics.

The trait is an ergonomic face, not a weaker contract.

## Conformance checklist

- [x] The component imports `taracea:app/types` major `1`, a supported minor,
      and exports `init`/`dispatch` with the typed signatures; anything else is
      rejected before `init`.
- [x] `init` is called exactly once; `dispatch` before `init` is a host bug.
- [ ] The same scripted sequence produces equal updates twice.
- [ ] A tree with an unknown kind, role, cycle, orphan or duplicate key is
      rejected whole.
- [x] Every limit is enforced after the typed value arrives and before mounting.
- [x] `err`, trap, fuel exhaustion and execution timeout unload the instance and
      leave no partial frame.
- [ ] A denied operation returns `err { code: denied }`; it does not fail the
      tree.
- [ ] Embedded mode passes the same script and trace as sandboxed mode.
- [ ] No pointer or handle crosses the boundary; native link passes owned values.

`taracea-wasm` enforces the import/export check, the call order and the limits.
The remaining rows need the effect broker (Phase 3) and the embedded parity run.
