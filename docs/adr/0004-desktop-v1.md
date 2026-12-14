# 0004 — Desktop V1: native shell, web renderer

- **Status:** accepted
- **Date:** 2026-12-13
- **Accepted:** 2026-12-14

## Context

Desktop is the third target. The two credible paths are a native renderer (GPU
drawing, own text stack) or a native shell around the web renderer already being
built for the browser.

A native renderer gives the best control and the most native feel. It also
duplicates the hardest parts of the web host — text editing, IME, selection and
accessibility — and delays the first desktop release by months.

## Decision

Desktop V1 is a **native shell around the web renderer**:

- `winit` for the window and event loop;
- `wry` for the WebView that runs the same DOM renderer;
- native shell for menus, dialogs, tray, drag and drop, deep links and
  single-instance handling;
- wasmtime for sandboxed apps and native link for embedded apps.

A native GPU host (`winit` + `vello` + `parley` + `accesskit`, same
`taracea-layout`) is a later, additive target behind its own ADR.

## Alternatives

| Alternative | Why not now |
| --- | --- |
| Native renderer first | Months of text/IME/a11y work before a desktop release. |
| Native toolkit wrappers (GTK/Cocoa/WinUI) | Three widget sets, three behaviors, the exact drift Taracea avoids. |
| Web only | Leaves desktop to a browser tab; no menus, tray or file associations. |

## Consequences

- Desktop ships with the web host's parity suite for free.
- The desktop product carries a WebView runtime and its memory profile.
- The native host remains a real option, and the shared layout makes it additive
  rather than a rewrite.
- The trigger for the native host is explicit: input latency, GPU-heavy views or
  OS integration that a WebView cannot provide.
