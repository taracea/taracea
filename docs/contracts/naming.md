# Naming registry

Names are decisions. This registry lists every name that appears in the ABI, the
Rust API, the WIT and the crates, with its status. A name is not final because a
document uses it; it is final when this registry says so.

**Status:** closed · 2026-12-14 · TN.10 accepted · target: `taracea:app/guest@1`

## Status

| Status | Meaning |
| --- | --- |
| `accepted` | Final; changing it is an ABI or release decision. |
| `proposed` | A recommendation exists; it needs accept/change. |
| `open` | Under review; do not bake it into code yet. |

All rows below are accepted as of 2026-12-14. The `proposed` and `open` states are
kept for future additions.

## Rules

1. Product and crates are ASCII, no accents: **Taracea**, `taracea`.
2. Rust types are `PascalCase`; fields and methods are `snake_case`.
3. Wire, JSON and WIT strings are `kebab-case` or lowercase, stable and closed.
4. A name means one thing. If two layers use different words for one concept, one
   of them is wrong.
5. Verbs for actions (`activate`, `call`), nouns for data (`Tree`, `Event`).
6. No abbreviations except `id`, `abi`, `ui`, `tui`, `wasm`, `dpi`, `html`.
7. A public name that crosses the ABI is versioned: renaming it is a breaking
   change, not an edit.
8. A name that appears in the WIT or a golden is never reused for another meaning.
9. WIT keyword cases are escaped in the `.wit` file (`%char`, `%result`); the
   semantic names are `char` and `result`.

## Accepted

| Name | Scope | Decision |
| --- | --- | --- |
| **Taracea** | product | T1.1 · 2026-12-14 |
| `taracea`, `taracea-*` | crates | T1.2 · 2026-12-14 |
| `@taracea/core` | npm | T1.2 · 2026-12-14 |
| `taracea` org | GitHub | T1.2 · 2026-12-14 |
| component wasm | artifact form | T3.1 · 2026-12-14 |
| `taracea:app@1` | WIT package | TN.1 · 2026-12-14 |
| `guest` | WIT world | TN.1b · 2026-12-14 |
| `taracea:app/guest@1` | ABI family | TN.1c / T3.0 · 2026-12-14 |
| `Element`, `.build()`, `.child()` | Rust builder | TN.8 · 2026-12-14 |
| typed WIT | ABI form | OI-04 · 2026-12-14 |
| ~~`resize` event~~ | contract | replaced by `context` (OI-06, accepted) |

## ABI

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Package | `taracea:app@1` | `taracea:ui@1`, `taracea:runtime@1`, `taracea:framework@1` | accepted 2026-12-14 | framework of apps, not only UI |
| World | `guest` | `app`, `component`, `ui` | accepted 2026-12-14 | full name `taracea:app/guest@1` |
| ABI family | `taracea:app/guest@1` | `taracea:app@1` | accepted 2026-12-14 | concrete package is `taracea:app@1.0.0`; the Rust `ABI` constant is diagnostic |
| Export 1 | ~~`describe`~~ | — | rejected by T3.0 | removed with the manifest |
| Export 1 | `init` | `start`, `create`, `open` | accepted 2026-12-14 | returns the first update |
| Export 2 | `dispatch` | `event`, `update`, `handle` | accepted 2026-12-14 | takes context + event, returns update |
| WIT file | `taracea-app.wit` | `app.wit`, `component.wit` | accepted 2026-12-14 | repository filename, not ABI |
| Artifact | `app.wasm` | `<name>.wasm`, `taracea-app.wasm`, `component.wasm` | accepted 2026-12-14 | build output name |
| Source dir | `app/` | `ui/`, `src/` | accepted 2026-12-14 | project layout |
| Opaque bytes | `bytes` | `string`, `json` | accepted 2026-12-14 | only `call` params and results |

### TN.1 availability check (2026-12-14)

| Candidate | crates.io | npm | PyPI |
| --- | --- | --- | --- |
| `taracea-ui` | free | free (`taracea-ui`, `@taracea/ui`) | free |
| `taracea-app` | free | free (`taracea-app`, `@taracea/app`) | free |
| `taracea-runtime` | free | free (`taracea-runtime`, `@taracea/runtime`) | free |
| `app` | taken | generic | — |
| `runtime` | taken | generic | — |

The WIT namespace `taracea:` is ours; there is no public WIT registry to check.
The derived crate/npm names are free but not reserved: anyone can take them until
we publish. Reserving them is OI-56; it only makes sense for an artifact we
actually plan to ship.

The UI core has no manifest, no grants and no signatures. `Manifest`, `describe`
and authorization live in the V2 platform profile, not in the core type table.

**Migration.** `taracea 0.0.1` and `@taracea/core 0.0.1` expose the string
`taracea:ui@1`. The new ABI family is `taracea:app/guest@1`; the Rust `ABI`
constant may carry that string for diagnostics, but it is not a manifest. A new
version must be published (OI-57). The old version remains in registry history; it
is not reused.

## Core types

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| App trait | `App` | `Application`, `Component` | accepted 2026-12-14 | Rust API |
| Context | `Context` | `Env`, `Environment`, `HostContext` | accepted 2026-12-14 | passed on every call |
| Update | `Update` | `Frame`, `Render`, `Change` | accepted 2026-12-14 | ABI result (tree + effects); `App::update` returns `Effects` |
| Tree | `Tree` | `ViewTree`, `ElementTree` | accepted 2026-12-14 | flat semantic tree |
| Node | `Node` | `Element`, `Item` | accepted 2026-12-14 | `Element` is the builder |
| Node id | `NodeId` | `Id`, `NodeRef` | accepted 2026-12-14 | tree-local |
| Node state | `NodeState` | `State`, `A11yState` | accepted 2026-12-14 | checked/expanded/selected |
| Props | `Props` | `Attrs`, `Attributes` | accepted 2026-12-14 | semantic properties |
| Kind | `Kind` | `Primitive`, `Widget`, `Tag` | accepted 2026-12-14 | closed set; matches the WIT |
| Role | `Role` | `A11yRole` | accepted 2026-12-14 | closed set; matches the WIT |
| Host features | `HostFeatures` | `Capabilities`, `Features` | accepted 2026-12-14 | separates medium features from platform authority |
| Builder | `Element` | `El`, `Builder`, `Ui` | accepted 2026-12-14 | `Element::new` |
| App method | `view` | `render`, `build` | accepted 2026-12-14 | kind is `container`; no conflict |
| App method | `update` | `event`, `reduce` | accepted 2026-12-14 | ABI export is `dispatch` |

The `view` conflict was load-bearing: `App::view()` returns an `Element`, and
`Kind::View` was a container. Resolved on 2026-12-14: the kind is `container`,
the method stays `view` (TN.4). `box` was rejected because it is a rectangle in
the Designer gist and in Rust.

`Update` and `App::update` share a word at different levels: `Update` is the ABI
result (tree + effects) assembled by the export, while `App::update` is the state
transition and returns `Effects`. The names stay; the distinction is part of the
contract.

## Events

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Activation | `activate` | `press`, `click` | accepted 2026-12-14 | keyboard and pointer |
| Edit | `change` | `input`, `edit` | accepted 2026-12-14 | committed value |
| Submit | `submit` | `enter`, `commit` | accepted 2026-12-14 | Enter in a text input |
| Focus | `focus` / `blur` | `focus-in` / `focus-out` | accepted 2026-12-14 | host-owned |
| Key event | `key` | `shortcut`, `chord` | accepted 2026-12-14 | the payload is `KeyChord` |
| Keyboard key | `KeyCode` | `Key`, `KeyName` | accepted 2026-12-14 | identity `key` stays on the node |
| Key chord field | `code` | `key` | accepted 2026-12-14 | avoids `key.key` |
| Pointer | `pointer` | `hover` | accepted 2026-12-14 | enter/leave/move |
| Context | `context` | `environment`, `resize` | accepted 2026-12-14 | replaces `resize` |
| Result | `result` | `reply`, `outcome`, `response` | accepted 2026-12-14 | correlated effect result |

## Effects

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Operation | `call` | `invoke`, `operation`, `request` | accepted 2026-12-14 | broker call |
| Focus | `focus` | `set-focus` | accepted 2026-12-14 | event notifies, effect requests |
| Scroll | `scroll_to` | `reveal`, `scroll-into-view` | accepted 2026-12-14 | reveal a node |
| Notification | `notify` | `toast`, `message` | accepted 2026-12-14 | transient |
| Clipboard | `clipboard` | `copy` | accepted 2026-12-14 | write text |
| Dialog | `dialog` | `modal` | accepted 2026-12-14 | typed request |
| Timer | `schedule` | `timer`, `after` | accepted 2026-12-14 | delayed result |
| Routing | ~~`navigate`~~ | — | rejected by T3.0 | embedder-owned, not an app effect |

## Kinds, roles, props

| Group | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Container | `container` | `box`, `panel`, `view` | accepted 2026-12-14 | `view` stays as the app method |
| Horizontal | `row` | `hstack` | accepted 2026-12-14 | flex row |
| Vertical | `column` | `vstack` | accepted 2026-12-14 | flex column |
| Space | `spacer` | `flex-space` | accepted 2026-12-14 | grow 1 |
| Text | `text` | `label`, `paragraph` | accepted 2026-12-14 | leaf |
| Heading | `heading` | `title` | accepted 2026-12-14 | leaf |
| Action | `button` | `action` | accepted 2026-12-14 | leaf |
| Input kind | `textbox` | `input`, `text-input` | accepted 2026-12-14 | matches the role |
| Table | `table` | `grid`, `data-table` | accepted 2026-12-14 | flex rows in V1 |
| Tab strip | `tablist` | `tabs`, `tabbar` | accepted 2026-12-14 | matches the role |
| Role | `textbox` | — | accepted 2026-12-14 | same as the kind |
| Role | `tablist` | — | accepted 2026-12-14 | same as the kind |
| Intent prop | `action` | `intent`, `id`, `command` | accepted 2026-12-14 | echoed in events |
| Label prop | `label` | `name`, `aria-label` | accepted 2026-12-14 | accessible name |
| Value prop | `value` | `text` | accepted 2026-12-14 | text input value |
| Overflow prop | `overflow` | `scroll` | accepted 2026-12-14 | visible/clip/scroll |
| Spacing type | `Thickness` | `Edges` | accepted 2026-12-14 | XAML/MAUI familiarity |
| Cross align | `AxisAlignment` | `Align` | accepted 2026-12-14 | explicit axis |
| Main justify | `ContentAlignment` | `Justify` | accepted 2026-12-14 | includes `SpaceEvenly` |
| Base type | `Element` + `Node` | `Block` | rejected | gist's `Block` is imperative; Taracea is declarative |
| Flex kind | `row` / `column` | `RowLayout` / `ColumnLayout` | accepted 2026-12-14 | `row` also names a table row; context disambiguates |

## Crates, hosts, CLI

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Facade | `taracea` | — | accepted | T1.2 |
| Core | `taracea-core` | `taracea-types` | accepted 2026-12-14 | types and `App` |
| Layout | `taracea-layout` | `taracea-geometry` | accepted 2026-12-14 | taffy engine |
| ABI | `taracea-abi` | `taracea-wire`, `taracea-bindings`, none | accepted 2026-12-14 | WIT package and generated bindings; no codec |
| Conformance | `taracea-conformance` | `taracea-spec`, `taracea-test` | accepted 2026-12-14 | scripted apps, goldens and effects |
| CLI | `taracea-cli` | `taracea` with binaries, `cargo-taracea` only | accepted 2026-12-14 | package with `taracea` and `cargo-taracea` binaries |
| Hosts | `taracea-host-tui`, `-web`, `-desktop` | `taracea-tui`, `-web`, `-desktop` | accepted 2026-12-14 | one crate per medium |
| Headless | `taracea-host-headless` | `taracea-headless` | accepted 2026-12-14 | uniform with the other hosts |
| Host core | `taracea-host-core` | `taracea-host-kit`, `taracea-trace` | accepted 2026-12-14 | shared command trace and identity diffing |
| Runtime | `taracea-wasm` | `taracea-runtime` | accepted 2026-12-14 | wasmtime loader for the sandboxed mode |
| Files demo app | `taracea-files` | `taracea-files-demo` | accepted 2026-12-14 | files-browser guest component |
| Demo embedder | `taracea-demo-host` | `taracea-files-host` | accepted 2026-12-14 | `fs.list` broker and native binaries |
| CLI verbs | `new`, `dev`, `check`, `build`, `bundle` | `init`, `run`, `package` | accepted 2026-12-14 | user-facing |
| Platform names | `tui`, `web`, `desktop`, `headless` | `terminal`, `browser`, `native` | accepted 2026-12-14 | Context and WIT |

## Review order

1. **TN.1** — ABI package and world.
2. **TN.2** — the three exports.
3. **TN.3** — artifact, source directory and WIT filename.
4. **TN.4** — core types; the `view` conflict is resolved with `container`.
5. **TN.5** — events and effects.
6. **TN.6** — kinds, roles and props.
7. **TN.7** — crates, hosts and CLI.
8. **TN.8** — builder methods.
9. **TN.6b** — names from the [Designer gist](../reference/designer-gist.md):
   `Thickness`, `AxisAlignment`/`ContentAlignment`, `SpaceEvenly`.
10. **TN.9** — WIT and JSON golden vocabulary.
11. **TN.10** — Rust/API names; closed 2026-12-14.

A change to a name that crosses the ABI reopens the related contract section and
bumps the ABI version. A change to a Rust-only name is cheaper but still updates
the docs before code.
