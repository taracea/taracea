# Naming registry

Names are decisions. This registry lists every name that appears in the ABI, the
Rust API, the WIT and the crates, with its status. A name is not final because a
document uses it; it is final when this registry says so.

**Status:** ABI closed · 2026-12-14 · Rust/API names close in TN.10 · target: `taracea:app/guest@1`

## Status

| Status | Meaning |
| --- | --- |
| `accepted` | Final; changing it is an ABI or release decision. |
| `proposed` | A recommendation exists; it needs accept/change. |
| `open` | Under review; do not bake it into code yet. |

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
| `taracea:app/guest@1` | ABI identifier | TN.1c / T3.0 · 2026-12-14 |
| `Element`, `.build()`, `.child()` | Rust builder | TN.8 · 2026-12-14 |
| typed WIT | ABI form | OI-04 · 2026-12-14 |
| ~~`resize` event~~ | contract | replaced by `context` (OI-06, accepted) |

## Open: ABI

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Package | `taracea:app@1` | `taracea:ui@1`, `taracea:runtime@1`, `taracea:framework@1` | accepted 2026-12-14 | framework of apps, not only UI |
| World | `guest` | `app`, `component`, `ui` | accepted 2026-12-14 | full name `taracea:app/guest@1` |
| ABI identifier | `taracea:app/guest@1` | `taracea:app@1` | accepted 2026-12-14 | the guest world is authoritative; the Rust `ABI` constant is diagnostic |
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
`taracea:ui@1`. The new guest world is `taracea:app/guest@1`; the Rust
`ABI` constant may carry that string for diagnostics, but it is not a manifest.
A new version must be published (OI-57). The old version remains in
registry history; it is not reused.

## Open: core types

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| App trait | `App` | `Application`, `Component` | open | Rust API |
| Context | `Context` | `Env`, `Environment`, `HostContext` | open | passed on every call |
| Update | `Update` | `Frame`, `Render`, `Change` | open | tree + effects |
| Tree | `Tree` | `ViewTree`, `ElementTree` | open | flat semantic tree |
| Node | `Node` | `Element`, `Item` | open | `Element` is the builder |
| Node id | `NodeId` | `Id`, `NodeRef` | open | tree-local |
| Node state | `NodeState` | `State`, `A11yState` | open | checked/expanded/selected |
| Props | `Props` | `Attrs`, `Attributes` | open | semantic properties |
| Kind | `Kind` | `Primitive`, `Widget`, `Tag` | open | closed set |
| Role | `Role` | `A11yRole` | open | closed set |
| Host features | `HostFeatures` | `Capabilities`, `Features` | accepted 2026-12-14 | separates medium features from platform authority |
| Builder | `Element` | `El`, `Builder`, `Ui` | open | `Element::new` |
| App method | `view` | `render`, `build` | accepted 2026-12-14 | kind is `container`; no conflict |
| App method | `update` | `event`, `reduce` | open | ABI export is `event` |

The `view` conflict was load-bearing: `App::view()` returns an `Element`, and
`Kind::View` was a container. Resolved on 2026-12-14: the kind is `container`,
the method stays `view` (TN.4). `box` was rejected because it is a rectangle in
the Designer gist and in Rust.

## Open: events

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Activation | `activate` | `press`, `click` | accepted 2026-12-14 | keyboard and pointer |
| Edit | `change` | `input`, `edit` | open | committed value |
| Submit | `submit` | `enter`, `commit` | open | Enter in a text input |
| Focus | `focus` / `blur` | `focus-in` / `focus-out` | open | host-owned |
| Key event | `key` | `shortcut`, `chord` | accepted 2026-12-14 | the payload is `KeyChord` |
| Keyboard key | `KeyCode` | `Key`, `KeyName` | accepted 2026-12-14 | identity `key` stays on the node |
| Key chord field | `code` | `key` | accepted 2026-12-14 | avoids `key.key` |
| Pointer | `pointer` | `hover` | open | enter/leave/move |
| Context | `context` | `environment`, `resize` | open | replaces `resize` |
| Result | `result` | `reply`, `outcome`, `response` | open | correlated effect result |

## Open: effects

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Operation | `call` | `invoke`, `operation`, `request` | open | broker call |
| Focus | `focus` | `set-focus` | open | request focus |
| Scroll | `scroll_to` | `reveal`, `scroll-into-view` | open | reveal a node |
| Notification | `notify` | `toast`, `message` | open | transient |
| Clipboard | `clipboard` | `copy` | open | write text |
| Dialog | `dialog` | `modal` | open | typed request |
| Timer | `schedule` | `timer`, `after` | open | delayed result |
| Routing | ~~`navigate`~~ | — | rejected by T3.0 | embedder-owned, not an app effect |

## Open: kinds, roles, props

| Group | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Container | `container` | `box`, `panel`, `view` | accepted 2026-12-14 | `view` stays as the app method |
| Horizontal | `row` | `hstack` | open | flex row |
| Vertical | `column` | `vstack` | open | flex column |
| Space | `spacer` | `flex-space` | open | grow 1 |
| Text | `text` | `label`, `paragraph` | open | leaf |
| Heading | `heading` | `title` | open | leaf |
| Action | `button` | `action` | open | leaf |
| Input kind | `textbox` | `input`, `text-input` | accepted 2026-12-14 | matches the role |
| Table | `table` | `grid`, `data-table` | open | flex rows in V1 |
| Tab strip | `tablist` | `tabs`, `tabbar` | accepted 2026-12-14 | matches the role |
| Role | `textbox` | — | accepted 2026-12-14 | same as the kind |
| Role | `tablist` | — | accepted 2026-12-14 | same as the kind |
| Intent prop | `action` | `intent`, `id`, `command` | open | echoed in events |
| Label prop | `label` | `name`, `aria-label` | open | accessible name |
| Value prop | `value` | `text` | open | text input value |
| Overflow prop | `overflow` | `scroll` | open | visible/clip/scroll |
| Spacing type | `Thickness` | `Edges` | accepted 2026-12-14 | XAML/MAUI familiarity |
| Cross align | `AxisAlignment` | `Align` | accepted 2026-12-14 | explicit axis |
| Main justify | `ContentAlignment` | `Justify` | accepted 2026-12-14 | includes `SpaceEvenly` |
| Base type | `Element` + `Node` | `Block` | rejected | gist's `Block` is imperative; Taracea is declarative |
| Flex kind | `row` / `column` | `RowLayout` / `ColumnLayout` | open | `row` also names a table row |

## Open: crates, hosts, CLI

| Name | Current | Alternatives | Status | Note |
| --- | --- | --- | --- | --- |
| Facade | `taracea` | — | accepted | T1.2 |
| Core | `taracea-core` | `taracea-types` | open | types and `App` |
| Layout | `taracea-layout` | `taracea-geometry` | open | taffy engine |
| ABI | `taracea-abi` | `taracea-wire`, `taracea-bindings`, none | open | WIT package/bindings; the codec may disappear |
| Conformance | `taracea-conformance` | `taracea-spec`, `taracea-test` | accepted 2026-12-14 | scripted apps, goldens and effects |
| CLI | `taracea-cli` + `cargo-taracea` | `cargo-taracea` only | open | binary naming |
| Hosts | `taracea-host-tui`, `-web`, `-desktop` | `taracea-tui`, `-web` | open | one crate per medium |
| Headless | `taracea-headless` | `taracea-host-headless` | open | test host |
| CLI verbs | `new`, `dev`, `check`, `build`, `bundle` | `init`, `run`, `package` | open | user-facing |
| Platform names | `tui`, `web`, `desktop`, `headless` | `terminal`, `browser`, `native` | open | Context and WIT |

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

A change to a name that crosses the ABI reopens the related contract section and
bumps the ABI version. A change to a Rust-only name is cheaper but still updates
the docs before code.
