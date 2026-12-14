# 0003 — App artifact and trust modes

- **Status:** accepted
- **Date:** 2026-12-13
- **Accepted:** 2026-12-14

## Context

Taracea must serve two different products with one framework:

- a **platform** that hosts third-party apps, where the app is untrusted code;
- a **product** built by one team, where the app is trusted and latency matters.

A native-only framework cannot run in a browser. A wasm-only framework pays a
sandbox tax on desktop even when isolation is not needed.

## Decision

The app artifact is a WebAssembly component implementing
`taracea:app/component@1`. Hosts may also link the same Rust crate natively
through the same contract.

| Mode | Runtime | Trust |
| --- | --- | --- |
| Sandboxed | wasmtime or the browser | untrusted |
| Embedded | native link | trusted |

The tree, events, effects and limits are identical. Only the runtime differs.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Native only | No browser target, no platform isolation. |
| Wasm only | Sandbox cost is permanent, even for first-party desktop apps. |
| Two contracts (C ABI for native, wasm for web) | Two things to version, test and keep in sync. |

## Consequences

- The ABI is versioned from day one; `taracea:app/component@1` is immutable.
- Hosts need a wasm runtime (wasmtime or `jco`) and an optional native path.
- Limits, host features and fuzzing are core work, not a later hardening pass.
  Platform authority and grants are a V2 profile, outside this contract.
- The framework can be a platform and a product framework without a fork.
