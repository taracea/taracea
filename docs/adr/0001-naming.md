# 0001 — Name: Taracea

- **Status:** accepted
- **Date:** 2026-12-13
- **Deciders:** Juan Chávez

## Context

The project is a cross-platform UI framework for systems tools: one Rust core
and three hosts (terminal, desktop, web). It needs a name that is available to
publish on crates.io and npm, ownable on GitHub and defensible as a brand.

The name must also pass the systems-tool test: it should read as engineering,
not decoration.

## Decision

The project is called **Taracea**.

- Product: Taracea.
- Crate namespace: `taracea-*` with the `taracea` facade.
- Code: `use taracea::prelude::*;`
- Canonical domain: `taracea.rs`; `taracea.dev` redirects.

## Why

*Taracea* is the Spanish word for marquetry: the craft of inlaying pieces of
different materials — wood, bone, metal — into a single, precise surface. That is
the thesis of the framework: one surface, three materials (cells, pixels, DOM),
with exact tolerances.

It is a technique, not an object. It reads as fitting and structure, not as
decoration, which is what a systems audience trusts. The Andalusian taracea is
also geometric and modular: repeatable pieces composing a pattern, the same
vocabulary as a component system.

## Alternatives considered

| Name | Outcome | Reason |
| --- | --- | --- |
| **Telar** | rejected | Occupied on crates.io by an active Rust UI framework with the same targets (`desktop`, `tui`, `web`, `android`), a `.rsx` template language and the whole `telar-*` prefix. |
| **Tapiz** | rejected | Available on crates/npm, but already used in adjacent software: Tapiz Service Platform (microservice orchestration), `juanfran/tapiz` (self-hosted whiteboard), Tapiz LMS, Tapiz ZBS. |
| **Trama** | rejected | Root name occupied on crates.io by an Obsidian vault parser. Viable only as `trama-ui`. |
| **Yunque** | rejected | `yunque-ui` already exists on GitHub. |
| **Umbral / Crisol / Vitral** | rejected | Taken on crates.io and npm. |
| **Tejido** | runner-up | Clean on crates/npm/PyPI/domains, but the GitHub user is taken and the metaphor (fabric) is softer than marquetry. |
| **Sillar** | runner-up | Fully clean, structural, but less distinctive and less evocative of composition. |

## Availability evidence (2026-12-13)

| Surface | `taracea` |
| --- | --- |
| crates.io | free |
| npm | unscoped `taracea` blocked by npm's similarity filter (too close to `tracer`); `@taracea/core` free and used |
| PyPI | free |
| GitHub user/org | free |
| `taracea.rs` | free (RNIDS) |
| `taracea.dev` / `.io` / `.app` | free |
| `taracea.com` / `.net` | registered since the 1990s — not pursued |
| Existing software | none found; only a furniture brand and a marketing agency, in unrelated classes |

Structure of the namespace: `taracea`, `taracea-core`, `taracea-layout`,
`taracea-abi`, `taracea-conformance`, `taracea-cli`,
`taracea-host-{tui,web,desktop,headless}` and `cargo-taracea` are all free.

## Consequences

- The bare `taracea` name is ours on crates.io; the `.com` is not, and the
  canonical domain is `taracea.rs`. This is normal for Rust projects.
- npm's unscoped name is blocked by its similarity filter (`taracea` vs
  `tracer`), so the JavaScript packages live under the `@taracea/` scope. The
  npm package is `@taracea/core`, not `taracea`.
- The crate is spelled without an accent, ASCII-only, as cargo requires.
- The trademark search is pending. Existing *Taracea* marks are in furniture
  (class 20) and marketing (class 35); software is classes 9 and 42. Low risk,
  to be confirmed before a commercial launch.
- Every future crate must be published to keep the prefix, and `taracea` must be
  published as a real `0.0.1`, not an empty placeholder.
