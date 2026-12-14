# Risks and open decisions

## Risks

| Risk | Why it matters | Mitigation |
| --- | --- | --- |
| Platform divergence | Three hosts slowly become three products; this is MAUI's failure mode. | One layout engine, one primitive contract, conformance kit and a per-host command trace in CI. |
| Web text, selection and IME | A DOM mirror with absolute geometry loses native text flow. | Real text elements, a hidden input for composition, ARIA; a CSS provider remains an escape hatch with its own parity suite. |
| Desktop is "web in a window" | A webview may not feel native enough for dense tools. | Accept for V1; define the trigger for the native GPU host (input latency, GPU-heavy views, OS integration). |
| Terminal fidelity | CJK/emoji widths, color depth, borders and focus differ per terminal. | Explicit color profiles, `unicode-width`, a golden corpus, and documented degradation per primitive. |
| WebAssembly overhead | Input latency and memory on desktop. | Native-link mode with the same contract; wasm by default only where isolation is required. |
| Bus factor | One maintainer is the norm for young frameworks, and it is fragile. | A second owner on crates.io, npm and GitHub; ADRs; conformance instead of tribal knowledge. |
| Scope creep | A framework can absorb years before it is useful. | Non-goals, phase gates and a V1 definition of done; no registry, no editor, no native widgets. |
| ABI lock-in | Early decisions become permanent. | Version from day one, additive changes only, `taracea:app/component@1` immutable. |
| Layout performance | Dense panels with hundreds of nodes. | Dirty-subtree layout, virtualization, a per-frame budget. |
| Adoption | A framework without users is a hobby. | Dogfood it on the author's systems tools first; publish real apps as proof. |
| Security | Untrusted apps in a host. | Host features, limits, fuel/epoch, fuzzing the decoder, fail closed; platform authority and grants are a V2 profile. |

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
| Desktop = native shell + web renderer | Reuses the web renderer; ships early; native GPU host stays additive. |
| No dynamic component registry in V1 | Composition happens in Rust at build time. |
| MIT OR Apache-2.0 | Standard Rust dual license. |

## Open decisions

ADRs 0002–0004 are proposed. The interface details for items 1–6 are now written
out in [`docs/contracts/`](../contracts/README.md); the authoritative list with
IDs, alternatives and triggers is the
[open-items register](../contracts/open-items.md). This list keeps the product,
scope and governance calls; accepting an item moves it into an ADR or a contract
update.

1. **App artifact.** Wasm always, or native-link as a first-class mode?
   *Recommendation:* both, behind the same contract (ADR 0003). Sandboxed wasm for
   platforms and third parties; native link for first-party product builds.
2. **Web renderer.** DOM mirror with shared geometry, or CSS layout for web?
   *Recommendation:* DOM mirror. Keep a CSS provider as a possible second
   profile only if the mirror fails a real text-editing case.
3. **Wire encoding.** Typed binary, or JSON for debuggability?
   *Recommendation:* typed binary with explicit tags; JSON only for the inspector
   and golden files.
4. **Props schema.** One typed struct for all kinds, or a schema per kind?
   *Recommendation:* a typed struct for V1 with a versioned schema; split per
   kind only when a kind needs exclusive fields.
5. **Accessibility depth.** Roles and labels only, or full state?
   *Recommendation:* add `checked`, `expanded`, `selected` before freezing V1.
6. **Terminal stack.** `crossterm` + a cell backend, or a higher-level widget
   library?
   *Recommendation:* `crossterm` plus our cell backend; `ratatui`'s buffer/backend
   may be reused, but Taracea owns widget semantics and snapping.
7. **Desktop shell.** `wry` webview, or a native toolkit?
   *Recommendation:* `wry` for V1; native GPU renderer later (ADR 0004).
8. **Package layout.** One crate, or facade plus `core`, `layout`, `abi`,
   `conformance`?
   *Recommendation:* facade plus the four crates; publish in dependency order.
9. **Governance.** Single maintainer, or a maintainers group from day one?
   *Recommendation:* single lead, but two owners on every registry and a written
   path to co-maintainers.
10. **First public apps.** Which systems tool proves V1?
    *Recommendation:* a file browser (terminal-first) and a service dashboard
    (web-first); both exercise tables, navigation, effects and focus.

## What would make us pivot

- If the web DOM mirror cannot support real text editing and accessibility
  without a parallel native text flow, web becomes a CSS provider and the shared
  engine is scoped to terminal and desktop.
- If wasm latency is unacceptable even after batching, native-link becomes the
  default and wasm the platform mode.
- If a primitive cannot be expressed in cells, it leaves the core rather than
  forcing a special case.
