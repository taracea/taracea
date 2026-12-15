# Roadmap

Phases are gated by exit criteria, not dates. Estimates assume one full-time
engineer and are indicative.

## Phase 0 — Decide

Design of record, normative contracts, naming and the decisions that would be
expensive to reverse.

- This directory, reviewed and accepted.
- [`docs/contracts/`](../contracts/README.md): ABI, data, goldens, layout and
  host, reviewed and accepted.
- [Open-items register](../contracts/open-items.md) reviewed: every item that
  blocks Phase 1 is accepted, and every deferred item has a trigger.
- ADRs 0002–0005: layout ownership, app artifact and trust modes, desktop
  strategy, typed WIT.
- Names secured: crates.io `taracea`, npm `@taracea/core`, GitHub `taracea`,
  GitHub Pages.

**Exit:** the design and the contracts are accepted, every Phase 1 blocker is
closed, and the scaffold decision (OI-37) is recorded. Deferred items with
triggers do not block the exit.

## Phase 1 — Contract and headless host

The smallest end-to-end slice: a tree crosses a boundary and is validated.

- WIT world `taracea:app/guest@1`: `init` and `dispatch`.
- TN.10 is closed (Tour 2); the naming registry is final before code.
- `taracea-core`: tree, keys and actions, roles, state, events, effects, `App`.
- Rewrite the `scaffold` branch against these contracts: keep CI and the taffy
  layout, replace core and ABI, drop the byte codec and historical names.
- WIT package and generated bindings; tree validation and validator fuzzing.
- Tree limits enforced here: 4096 nodes, depth 64, 64 KiB strings, 256 effects.
- `taracea-conformance`: scripted app, golden trees and effects, no TTY.
- A scripted broker for effect goldens; it executes no real operation yet.
- A demo app that compiles to a wasm component: `wit-bindgen` plus
  `wasm-tools component new` in CI (the `cargo taracea` tool arrives in Phase 7).

**Exit:** the conformance kit loads the demo, sends a scripted event sequence and
matches tree and effects against golden JSON; malformed payloads fail closed.

## Phase 2 — Shared layout

- `taracea-layout` over taffy with host-provided shaped-text and chrome metrics.
- Pixel and cell snapping rules.
- Golden geometry for the same trees in both profiles.
- Dirty-subtree recomputation (optional; V1 may recompute the whole tree).

**Exit:** the same demo produces exact golden rectangles for pixels and cells;
the terminal snap never produces a zero-size interactive target.

**Status:** landed in `0.1.0`; the engine, snapping, text breaking and the
`bounds`/`text` trace are implemented and covered by `taracea-layout` and a
`demo-layout.json` golden. Dirty-subtree recomputation is deferred.

## Phase 3 — Terminal host

The first real renderer.

- Cell renderer, text truncation and wrapping. Borders only if OI-22 lands;
  otherwise panels use spacing and headings.
- Focus ring, Tab order, portable key chords.
- Table and tablist primitives.
- A minimal real broker in the demo embedder (file system) so `call` works end
  to end.
- Host-feature matrix and degradation, including TUI clipboard only when OSC 52
  is verified.
- Truecolor / 256 / 16 / mono profiles.
- ANSI snapshots and the shared command trace.

**Exit:** a files browser runs from the wasm artifact: navigate, refresh, focus,
quit; cell snapshots are stable.

**Status:** the exit criterion is met. `taracea-host-tui` has the cell buffer,
text truncation, wide-glyph handling, focus order, keyed focus preservation,
`autofocus`, the `focus` effect, Tab/Shift+Tab/Enter/Space routing, ANSI output,
the `crossterm` backend with raw mode and alternate screen, a status line,
resize, vertical scrolling, single-line text editing, the shared command trace
in `taracea-host-core` (parity-tested against headless), the ten semantic
tokens resolved through terminal, light, dark, truecolor, 256, 16 and mono
palettes with `theme` trace commands, and mouse hit testing with click
activation and wheel scrolling. `apps/files` is the files-browser
component; `apps/demo-host` provides the real `fs.list` broker, the native
`taracea-files-tui`, the sandboxed `taracea-files-wasm-tui` and the sandboxed
call test. `WasmApp` adapts a validated wasm instance to the host `App`
contract, so the app navigates, refreshes, focuses and quits from the artifact.
Still open: horizontal scroll, selection/clipboard/IME, asynchronous broker
hardening, and the web/desktop fronts. See [tui.md](tui.md), [broker.md](broker.md)
and [files-app.md](files-app.md).

## Phase 4 — Web host

The same artifact, a different medium. The test web server for the browser
preview binds `0.0.0.0:5180`.

- DOM mirror with absolute positioning from shared geometry.
- ARIA, keyboard navigation, hidden input for IME and composition.
- Host features: hover, pointer, clipboard, dialogs and screen reader.
- Playwright DOM snapshots and axe checks.
- Worker isolation mode.

**Exit:** the same wasm and the same event script produce the same semantic tree
and effects on web and TUI; parity suite green.

**Status:** exit criterion met in `0.4`. The app and `taracea-host-web-wasm` run in
the browser as WebAssembly components transpiled with `jco` inside a module
worker; the DOM renderer consumes the host frame, and input never crosses HTTP.
`taracea-host-web` owns focus, editing, scroll, hit testing and pixel geometry.
The `taracea-files-web` preview serves the bindings on `0.0.0.0:5180` and exposes
only a demo `/api/call` broker for `fs.list`; an embedder such as Anthracite
replaces that transport. Semantic parity between the terminal and the browser is
covered by `apps/demo-host/tests/parity.rs` for both the native and the sandboxed
app, and the browser mirror, aria snapshot and axe checks run in Playwright.
Text input uses a hidden element for native IME composition with the host-owned
caret, and layout uses canvas-measured advances and font box with a deterministic
fallback. The DOM mirror uses native `<button>`, `<h2>` and `<output>` (with
`tabindex="-1"` and a CSS reset) while tables and textboxes keep ARIA `div`s;
that remaining debt is recorded in [web.md](web.md#tech-debt).

## Phase 5 — Desktop host

- `winit` + `wry` shell around the web renderer.
- Native menus, dialogs, tray, drag and drop, deep links, single instance.
- Desktop shell features stay in the embedder; the app does not receive their
  events in V1.
- wasmtime (sandboxed) and native-link (embedded) modes.

**Exit:** the same app runs on all three hosts from the same artifact; shell
integration tests pass.

**Status:** V1 shell done (tray and the native-link runtime deferred). On Linux
`taracea-host-desktop` is a GTK window with a native menu bar, folder dialog,
drag and drop, `--open` deep links and a single-instance control port; on
macOS/Windows it is the `winit` + `wry` shell. `taracea-files-desktop` serves
the same page and broker in sandboxed mode: the app component runs in wasmtime
with the shared `WebHost` state and the broker handles `call`, while the page
only renders frames from `/api/command`. `scripts/smoke-desktop.sh` boots it
under Xvfb and passes when a non-empty frame renders; the `desktop_engine` test
checks the listing and key dispatch against the real component; the `desktop` CI
job installs WebKit/GTK/Xvfb and runs clippy, the engine test, the smoke and
`scripts/package-desktop.sh`. The same app artifact runs on all three hosts,
satisfying the phase exit; tray, native-link and native menus on macOS/Windows
stay additive follow-ups. On the musl toolchain the final binary needs dynamic
linking (`-C target-feature=-crt-static -L/usr/lib -L/lib`).

## Phase 6 — Effects hardening and runtime limits

- Denial semantics, cancellation and audit logs for the broker.
- Async results and timeouts hardened against fuzzing.
- Fuel, memory, epoch and call-payload limits under fuzzing; tree limits are
  already enforced in Phase 1.

**Exit:** a denied operation is explicit and auditable; an oversized tree or a
fuel-exhausted instance fails closed.

**Status:** exit criterion met. The broker records a bounded audit trail with the
outcome code for every call and enforces a concurrent-call budget
(`docs/design/broker.md`); the browser client times out and cancels in-flight
calls with explicit `timeout`/`cancelled` results; wasmtime runs with
host-configured fuel, memory and an epoch execution deadline, poisoning the
instance on exhaustion, a timeout or a fatal guest error; and a fixed-seed fuzz
pass covers the validator, events, broker payloads and mutated components.
Coverage-guided fuzzing remains optional: it needs a glibc runner with a nightly
toolchain and `cargo-fuzz`, while the reference environment is stable musl.
Resources are configured per instance (`WasmHost::with_resources`, therefore per
app); the wasmtime upgrade waits for the workspace MSRV to rise above `1.88`.

## Phase 7 — Tooling and packaging

- `cargo taracea new / dev / check / build / bundle`.
- Hot reload as rebuild-and-reload.
- Inspector: tree, boxes, events, effects, frame timeline.
- Version checks in every host; signed artifacts belong to the platform profile.

**Exit:** a new project is created, built and run on three targets from one
command; the versioned artifact loads in all hosts. Signing belongs to the
platform profile. This is `0.7.0`, the V1 release.

## Phase 8 — After V1

- Native GPU desktop host (vello + parley + accesskit).
- Android host (backlog; needs a glibc environment with KVM/emulator or a
  device): WebView shell with a JNI bridge (or `wry` + `tao`), native transport
  in `app.js`, pixel touch scrolling, pointer-based caret/selection and
  Copy/Cut/Paste, IME/insets, SAF broker for `fs.list`, deep links and single
  instance, plus a decision on `Platform::Android` (ABI v2) versus
  `Platform::Desktop` + `HostFeatures`. Blocked in the reference container:
  Alpine/musl has no supported NDK toolchain and no `/dev/kvm`/emulator.
- Virtualized lists and `visible_range`.
- Animation and transitions.
- i18n and bidirectional text.
- Dynamic component loading, if the need is proven.
- Hot reload with state preservation.
- Platform authority/capability profile (V2): manifest, grants, signatures and
  routing, separate from `taracea:app/guest@1`.

## Status

| Item | State |
| --- | --- |
| Naming and namespaces | done |
| Design of record | accepted 2026-12-14 |
| Contracts (ABI, data, goldens, layout, host) | accepted 2026-12-14 |
| Review tour and open-items register | closed 2026-12-14; TN.10 closed |
| Versions | 0.1 core · 0.2 layout · 0.3 TUI · 0.4 web · 0.5 desktop · 0.6 effects/limits · 0.7 tooling = V1 |
| `scaffold` branch (tree, layout, byte codec) | rewrite against the contracts (2026-12-14) |
| Phase 1 | core, conformance, ABI bindings, headless tree host, demo component and the `taracea-wasm` loader landed |
| Phase 3 (terminal host) | exit criterion met: native and sandboxed files browser with themed truecolor/256/16/mono output, mouse clicks and wheel scrolling |
| crates.io / npm / GitHub / Pages | done |
| Hosts, conformance, tooling | Phase 3 and Phase 4 exits met; desktop and tooling pending |

## Definition of done for V1

One view, authored once, runs from the same versioned artifact on the terminal,
the web and the desktop, navigates and mutates through an operation, passes the
conformance, geometry and host suites, and is created, built and run on the three
targets by one command. Signing belongs to the V2 platform profile.
