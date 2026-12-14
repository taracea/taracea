# Contributing

## Before you start

- Open an issue for anything larger than a bug fix.
- Read `docs/adr/0001-naming.md` for the project's shape and vocabulary.
- Keep the core portable: `taracea-core` and `taracea-layout` must not depend on
  a platform, a terminal, a browser or a windowing system.

## Build and test

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo doc --workspace --no-deps
```

CI runs the same four commands on every pull request.

## Rules

- No `unsafe` in the framework crates.
- Every public item is documented; `missing_docs` is a warning we treat as an
  error in review.
- New primitives need: a `Kind`, a builder, a wire tag, a golden test and a
  documented degradation rule for hosts that cannot implement them.
- ABI changes are additive. `taracea:app@1` is immutable; a breaking change is a
  new package version.
- Commit messages: `type(scope): summary` (`feat`, `fix`, `docs`, `test`,
  `refactor`, `chore`).

## License

By contributing you agree that your contribution is licensed under
MIT OR Apache-2.0, without additional terms.
