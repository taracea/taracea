# Security policy

Taracea runs application UI code that may be untrusted. The host is trusted; the
app is not. A report that shows an app escaping its capabilities, exceeding a
limit, or making a host panic is a security issue.

## Reporting

Do not open a public issue for a vulnerability. Use GitHub's private
vulnerability reporting on <https://github.com/taracea/taracea/security/advisories/new>
or email `security@taracea.rs`.

Include a minimal reproduction, the affected crate and version, and the impact.
We aim to acknowledge within 72 hours.

## Scope

- `taracea-abi`: decoder bounds, tag handling, limits, allocation.
- `taracea-layout`: panics or unbounded work on adversarial trees.
- Hosts: capability enforcement, effect brokering, sandbox boundaries.

## Out of scope

- Denial of service through an app that is allowed to allocate up to its
  configured limits.
- Issues that require a malicious host; the host is the trust boundary.
