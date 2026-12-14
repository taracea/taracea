# Risks and open decisions

## Risks

| Risk | Why it matters | Mitigation |
| --- | --- | --- |
| Platform divergence | Three hosts slowly become three products; this is MAUI's failure mode. | One layout engine, one primitive contract, conformance kit and a per-host command trace in CI. |
| Web text, selection and IME | A DOM mirror with absolute geometry loses native text flow. | Real text elements, a hidden input for composition, ARIA; a CSS provider remains an escape hatch with its own parity suite. |
| Desktop is "web in a window" | A webview may not feel native enough for dense tools. | Accept for V1; move to the native GPU host when a [pivot trigger](#what-would-make-us-pivot) fires. |
| Terminal text fidelity | CJK/emoji widths, color depth, borders and focus differ per terminal. | Explicit color profiles, `unicode-width`, a golden corpus, and documented degradation per primitive. |
| Terminal input ambiguity | Escape sequences, bracketed paste, focus events and keyboard protocols differ per terminal. | `crossterm`, a documented protocol set, a sequence corpus and the shared trace. |
| WebAssembly overhead | Input latency and memory on desktop. | Native-link mode with the same contract; wasm by default only where isolation is required. |
| Wasmtime staleness | The sandboxed runtime is pinned at `38` to keep the `1.88` MSRV; an older runtime accumulates fixes. | Track wasmtime releases; raise the MSRV or vendor backports before hosting third-party apps. |
| Bus factor | One maintainer is the norm for young frameworks, and it is fragile. | A second owner on crates.io, npm and GitHub; ADRs; conformance instead of tribal knowledge. |
| Scope creep | A framework can absorb years before it is useful. | Non-goals, phase gates and a V1 definition of done; no registry, no editor, no native widgets. |
| ABI lock-in | Early decisions become permanent. | Version from day one, additive changes only, `taracea:app/guest@1` immutable. |
| Layout performance | Dense panels with hundreds of nodes. | A per-frame budget; V1 recomputes the whole tree, and dirty subtrees plus virtualization are later. |
| Adoption | A framework without users is a hobby. | Dogfood it on the author's systems tools first; publish real apps as proof. |
| Security | Untrusted apps in a host. | Host features, limits, fuel/epoch, fuzzing the validator, fail closed; platform authority and grants are a V2 profile. |
| Desktop verification environment | The reference container builds with musl and, by default, has no GTK/WebKit or display server. | Resolved for build and smoke tests: `apk add webkit2gtk-4.1-dev xvfb dbus`, musl dynamic linking (`-C target-feature=-crt-static -L/usr/lib -L/lib`), and `Xvfb` + `dbus-run-session` run a minimal `winit` + `wry` WebView. The full host is still pending implementation. |

## Decisions already taken

| Decision | Rationale |
| --- | --- |
| Name: **Taracea** | Marquetry: many materials, one precise surface. Clean namespace. See ADR 0001. |
| Shared layout in the host | Parity is the product; per-host engines guarantee drift. |
| Terminal first | Cheapest host and the harshest constraint; it exposes over-abstraction early. |
| Rust builder, no DSL | The builder is the contract; a macro can add sugar without changing the ABI. |
| Elm-style `view`/`update` | Deterministic, testable, no async in the app. |
| Flat tree | Cheap to encode, bound and validate. |
| Effects are async, results are events | No blocking calls, no second export, no async runtime in the app. |
| Focus owned by the host | Tab order and focus must not diverge per platform. |
| Typed WIT, not a byte wire | ADR 0005: one schema, generated bindings, no hand-written codec; JSON is only for goldens and the inspector. |
| DOM mirror with shared geometry | The web host positions real text elements from engine rects; CSS does not lay out the app. |
| One props record | A single WIT record with kind defaults; no per-kind schema in V1. |
| Roles, labels and state | `checked`, `expanded` and `selected` are in V1; richer table semantics later. |
| `crossterm` plus an owned cell backend | `ratatui`'s buffer may be reused; Taracea owns semantics and snapping. |
| Desktop = native shell + web renderer | Reuses the web renderer; ships early; native GPU host stays additive. |
| Facade plus five crates | `taracea`, `taracea-core`, `taracea-layout`, `taracea-abi`, `taracea-conformance`; plus `taracea-wasm` and `taracea-headless`. |
| First proof apps | File browser (TUI-first) and service dashboard (web-first). |
| Rewrite `scaffold` | Keep the workspace, CI and the taffy layout; drop the byte codec and historical names. |
| MIT OR Apache-2.0 | Standard Rust dual license. |

## Open decisions

The interface decisions are frozen in [`docs/contracts/`](../contracts/README.md);
the authoritative list with IDs, alternatives and triggers is the
[open-items register](../contracts/open-items.md). Only product, governance and
operations calls remain here:

1. **Governance.** Single lead, or a maintainers group from day one?
   *Recommendation:* single lead, but two owners on every registry and a written
   path to co-maintainers; name the second owner before the first public release
   (OI-35).
2. **Domains.** Buy `taracea.rs`/`taracea.dev` now, later, or never?
   *Recommendation:* defer until the `0.1.0` announcement or the first public app
   (OI-38).
3. **Trademark.** Is a search and registration worth it before commercial use?
   *Recommendation:* search before any paid or commercial distribution (OI-54).

## What would make us pivot

- **Web mirror to CSS provider.** If multiline editable text with native
  selection, spellcheck or composition cannot pass the editing and accessibility
  suites without duplicating layout, web becomes a CSS provider and the shared
  engine is scoped to terminal and desktop.
- **Wasm to native link by default.** If the p95 input-to-paint latency in the
  desktop WebView exceeds 16 ms on the reference app, native link becomes the
  default and wasm the platform/isolation mode.
- **Native GPU host.** Build it when the p95 input-to-paint latency exceeds 16 ms,
  a view needs more than 4096 nodes at 60 Hz, or an OS integration is not
  reachable through `wry`.
- **Primitive leaves the core.** If a primitive cannot be expressed in cells, it
  leaves the core rather than forcing a special case.
- **No suite, no host.** A host that cannot run the conformance suite in CI is not
  published, regardless of how complete it looks.
