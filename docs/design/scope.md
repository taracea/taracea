# Scope

Taracea is a UI framework, not an application platform. This page is the boundary
that keeps the core small and the platform concerns in the embedder.

## In scope

- The semantic tree, layout, input, focus, scrolling, text editing,
  accessibility and theme.
- The app↔host contract: `init`/`dispatch`, `Context`, events, effects, limits
  and validation.
- Hosts for terminal, web, desktop and headless, plus the conformance kit,
  goldens, inspector and tooling.
- Generic effects: `focus`, `scroll_to`, `dialog`, `notify`, `clipboard`,
  `schedule` and the opaque `call` seam.
- One shared geometry: the host supplies metrics and snapping; the engine owns
  boxes and line boxes.

## Out of scope

These belong to the embedder (Anthracite or the product that loads the app), not
to the UI core:

- app identity, installation, manifests, grants, signatures and bundles;
- routing, deep links, Intents, capability resolution and service discovery;
- operation catalogs, RPC schemas and payload encodings;
- component registries, background services and IPC;
- remote UI services, thin-client transports, per-client sessions and connection
  lifecycle;
- native menus, tray, drag and drop and shell integration;
- native widgets, a styling system beyond semantic theme tokens, an editor or a
  package manager.

## Placement

The app runs on the host. In both runtime modes the host owns the component
instance and calls `init`/`dispatch` in process: the tree, the effects and the
geometry never leave it. There is no remote app mode, no thin client, no attach
or detach and no session id in the core.

A service that projects a UI to remote clients (the Anthracite model) can be
built **on top of** Taracea: a server runs the host and its own transport carries
the tree and the command trace to thin clients. That projection is embedder
code. Taracea makes it possible — the tree is plain data and the trace is
deterministic — but does not require it, ship it or design around it. Nothing in
`Context`, the event set, the effects or the ABI assumes a connection, a peer or
a session.

The JSON in [goldens](../contracts/goldens.md) is the test convention, not a
remote protocol.

## The seam

`call(op, params) -> result` is the only platform seam. Taracea defines the
envelope:

- `request`: correlation id;
- `op`: opaque operation name;
- `params`: opaque bytes;
- `Ok`/`Err`: outcome with a code and a message.

Taracea does **not** define which operations exist, who may call them, what `op`
means, how `params` are encoded, or how an operation is resolved. The embedder's
broker owns all of that.

`action` on a node is an app-defined `u32` for UI events. It is **not** an
Android-style Intent and has no routing or capability semantics.

## Encoding

The core does not require an encoding. The reference V1 convention used by the
demo, the conformance broker and the examples is UTF-8 JSON, one JSON value per
payload:

- UTF-8 only; no duplicate keys; no `NaN` or `Infinity`;
- size and depth limits enforced by the broker;
- binary data as base64 only for small blobs; large data uses a handle or a
  separate operation.

A host and an app that agree on another encoding (CBOR, for example) are still
conformant; the UI core never decodes either side. BSON, JSON, CBOR and typed
schemas are **embedder decisions**, not ABI requirements.

## Intents and capabilities

Android-style Intents, capability tokens, grants and resolution are platform
features. They belong to the embedder or a V2 platform profile, not to
`taracea:app/guest@1`:

- an Intent is a request for resolution; a capability is an unforgeable right;
- Taracea does not model either, and does not add `intents` to `HostFeatures`;
- an app that needs them uses `call` or an embedder API.

`HostFeatures` describes the medium (`hover`, `pointer`, `clipboard`, `dialogs`,
`screen_reader`). It is not an authority grant and not a service registry.

## Rule

> If a feature needs a registry, a policy, identity, signatures, routing,
> resolution or an IPC schema, it does not belong to Taracea.

## Decision

Accepted 2026-12-14. The first review tour and the audit use this boundary.
