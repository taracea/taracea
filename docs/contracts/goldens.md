# Goldens: JSON for tests and the inspector

The live ABI is typed WIT. This document defines the JSON projection used by the
conformance kit, the inspector and review diffs. It is not a wire format and no
host decodes it in place of [`taracea-app.wit`](taracea-app.wit).

## Envelope

A golden file wraps one typed value with the contract it belongs to:

```json
{
  "abi": "taracea:app/guest@1",
  "kind": "update",
  "value": { "tree": { "root": 0, "nodes": [] }, "effects": [] }
}
```

| Field | Meaning |
| --- | --- |
| `abi` | The ABI family that produced the value; a mismatch is a failing test. |
| `kind` | `context`, `event`, `update` or `tree`. |
| `value` | The typed value, projected as JSON. |

There is no separate golden version. The `abi` string carries the ABI family; a
change to the schema changes the projection and the golden. `@1` names the major
family; the concrete package is `taracea:app@1.0.0`. The produced component may
expose `root:component` importing `taracea:app/types@1.0.0`; the suite pins the
minor it tests.

## Projection rules

- Records are JSON objects with the WIT field names in kebab-case.
- Enums are strings: `"textbox"`, `"space-between"`, `"not-supported"`.
- Variants are one-key objects: `{ "call": { ... } }`, `{ "focus": 3 }`,
  `{ "none": null }`.
- Flags are arrays of set names: `["hover", "pointer"]`; an empty flag set is
  `[]`.
- `option<T>` is `null` or the value.
- `list<T>` is a JSON array; order is significant.
- `u32` and `u64` are JSON numbers. A key above `2^53 - 1` is emitted as a
  decimal string to avoid precision loss, and the golden reader accepts both.
- `f32` is a JSON number; values are finite and `-0.0` is written as `0.0`.
- `bytes` (`list<u8>`, only in operation payloads) is a base64 string.
- `char` is a one-character JSON string.

The full value is always present: a golden has every record field, every effect
and every node. Omission is an error, not an implicit default.

## Canonical order

- Tree nodes are in pre-order; `root` is the first node.
- Children are in visual order.
- Effects are in the order returned by the app.
- A context's optional `cell` is `null` on non-terminal hosts.

Two goldens are equal when their JSON values are structurally equal. Key order
does not matter; array order does.

## Example: minimal update

```json
{
  "abi": "taracea:app/guest@1",
  "kind": "update",
  "value": {
    "tree": {
      "root": 0,
      "nodes": [
        {
          "id": 0,
          "key": null,
          "kind": "container",
          "role": "none",
          "state": { "checked": null, "expanded": null, "selected": null },
          "props": {
            "text": null,
            "value": null,
            "label": null,
            "action": null,
            "grow": 0.0,
            "shrink": 1.0,
            "basis": { "auto": null },
            "padding": { "top": 0.0, "right": 0.0, "bottom": 0.0, "left": 0.0 },
            "gap": 0.0,
            "align": "stretch",
            "justify": "start",
            "wrap": false,
            "overflow": "visible",
            "min-width": null,
            "min-height": null,
            "max-width": null,
            "max-height": null,
            "disabled": false,
            "focusable": false,
            "autofocus": false
          },
          "children": []
        }
      ]
    },
    "effects": []
  }
}
```

## Validation

The host validates the typed value, not the JSON:

- the tree rules in [data.md](data.md#tree), including identity, kinds, roles and
  props;
- the limits in [data.md](data.md#limits): nodes, depth, children, strings and
  effects;
- the capability claims in [host.md](host.md#host-features-and-degradation).

A malformed golden is a test failure, not a host input. The conformance kit
rejects a golden whose `abi` is not the world under test, and a value that does
not match the schema.

## Conformance checklist

- [ ] Every typed value round-trips through the projection and back to an equal
      typed value.
- [ ] Enums, variants, flags, options and bytes use the spellings above.
- [ ] Tree order, child order and effect order are preserved.
- [ ] A golden with a different `abi` is rejected.
- [ ] A golden with a missing field or an unknown variant is rejected.
- [ ] A golden with a tree that violates identity or limits is rejected.
- [ ] The minimal update example is a valid golden.

## Why not a byte wire

The byte wire was the earlier design: one binary frame, explicit tags, a
`WIRE_VERSION` and a hand-written codec. It bought a compact frozen format and
pre-decode length checks. It cost a second schema, a manual encoder/decoder and a
version to keep in sync with the component world.

With typed WIT, the schema is the contract and the bindings are generated. JSON
is enough for the places that need a stable, human-readable artifact: goldens,
the inspector and review diffs. The hot path never sees JSON.
