# 0002 — Shared layout in the host

- **Status:** accepted
- **Date:** 2026-12-13
- **Accepted:** 2026-12-14

## Context

Three hosts must render one interface. Letting each host use its native layout
engine (CSS in the browser, Yoga or a terminal grid in the TUI, a native toolkit
on desktop) is the cheapest path per host and the fastest route to divergence:
the same tree produces different order, proportions and wrapping, and every
layout bug is fixed three times.

Putting the engine in the app's WebAssembly instance is the other extreme. It
gives one geometry, but untrusted code measures text and consumes host CPU, and
the app gains a capability it should not need.

## Decision

One implementation, `taracea-layout`, built on taffy. It runs in the **host**,
compiled natively for the terminal and desktop hosts and to WebAssembly for the
browser host.

The app produces a semantic tree. The host supplies synchronous text metrics and
snaps the computed rectangles to pixels or cells. The app cannot measure or query
geometry.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Per-host layout engines | Guarantees drift; parity becomes a manual review. |
| Layout inside the app wasm | Untrusted geometry and measurement; host loses control of the budget. |
| Layout as a separate service | A round trip per frame; no benefit at this scale. |

## Consequences

- Web loses native CSS layout: the DOM becomes a positioned mirror, and text
  selection, IME and accessibility need explicit work.
- The engine version becomes part of the host profile and the conformance suite.
- The app gets no `getBoundingClientRect` equivalent; if a real need appears it
  is a capability with a measured cost.
