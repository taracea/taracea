# Wire: the byte spelling

[data.md](data.md) defines what a value means; this document defines its exact
bytes. A host MUST reject anything that does not match this spelling. There is no
best-effort decoding.

## Frame

Every message is one frame:

```text
u16   wire_version   // little-endian; currently 1
u8    message_kind
...   body
```

| Kind | Value | Body | Direction |
| --- | --- | --- | --- |
| `context` | `1` | context | host → app (`init`) |
| `event` | `2` | context + event | host → app (`event`) |
| `update` | `3` | tree + effects | app → host |
| `manifest` | `4` | manifest | app → host (`describe`) |

The frame length is supplied by the transport (the WIT `list<u8>` length, a
`Vec<u8>` in native link, or a file length). A frame has no trailing bytes: after
the last field the decoder MUST see exactly zero remaining bytes.

## Primitives

| Name | Spelling |
| --- | --- |
| `u8` | one byte |
| `u16` | two bytes, little-endian |
| `u32` | unsigned LEB128, 1..=5 bytes, minimal |
| `u64` | unsigned LEB128, 1..=10 bytes, minimal |
| `f32` | four bytes, little-endian IEEE-754 |
| `bool` | `0x00` or `0x01`; any other byte is invalid |
| `string` | `u32` byte length, then UTF-8 bytes |
| `bytes` | `u32` byte length, then raw bytes |
| `list<T>` | `u32` count, then `count` items |
| `option<T>` | `0x00` (none) or `0x01` (some) followed by the value |
| enum | `u8` tag |
| mask | `u32` bitset |

Canonical rules:

- Varints MUST be minimal. `0x80 0x00` is an overlong zero and is invalid.
- `f32` values MUST be finite. NaN and infinity are invalid. `-0.0` is encoded as
  `0.0`; a decoder MAY accept `-0.0` but MUST re-encode it as `0.0`.
- Strings MUST be valid UTF-8. Lengths are byte lengths, not character counts.
- A string length MUST NOT exceed `max_string` or the remaining frame; a byte
  length MUST NOT exceed the remaining frame.
- A list count MUST NOT exceed the remaining frame or the field's limit before
  allocating.
- Enum tags and mask bits are closed sets in V1. An unknown tag or bit is an
  error, not a forward-compatible value.
- Booleans are canonical `0x00`/`0x01`; `0x02` is invalid.

## Context

```text
context:
  u8    platform           // 0 tui, 1 web, 2 desktop, 3 headless
  f32   viewport.width
  f32   viewport.height
  f32   scale
  u8    theme              // 0 light, 1 dark, 2 terminal
  u32   capabilities       // mask, bits below
  u8    color              // 0 mono, 1 ansi16, 2 ansi256, 3 truecolor, 4 srgb
  u8    has_cell           // 0 or 1
  f32   cell.width         // if has_cell
  f32   cell.height        // if has_cell
  u8    reduced_motion     // 0 or 1
```

Capability bits:

| Bit | Capability | Bit | Capability |
| --- | --- | --- | --- |
| 0 | `hover` | 6 | `native_menus` |
| 1 | `pointer` | 7 | `tray` |
| 2 | `images` | 8 | `dnd` |
| 3 | `animation` | 9 | `deep_links` |
| 4 | `clipboard` | 10 | `screen_reader` |
| 5 | `dialogs` | 11..31 | reserved, MUST be 0 |

## Event

```text
event:
  u8    kind               // 0..8, table below
  u8    has_node; u32 node
  u8    has_key;  u64 key
  u8    has_action; u32 action
  u8    has_request; u32 request
  payload                  // determined by kind
```

| Kind | Value | Payload |
| --- | --- | --- |
| `press` | `0` | none |
| `change` | `1` | `string` (full value) |
| `submit` | `2` | `string` (full value) |
| `focus` | `3` | none |
| `blur` | `4` | none |
| `key` | `5` | key chord |
| `pointer` | `6` | `u8` transition, `f32` x, `f32` y |
| `context` | `7` | none |
| `result` | `8` | outcome |

Key chord:

```text
u8    tag
...   payload: u32 scalar if tag == 0 (Char), otherwise none
u8    modifiers            // bit 0 ctrl, 1 alt, 2 shift, 3 meta
```

| Tag | Key | Tag | Key |
| --- | --- | --- | --- |
| 0 | `Char(char)` | 8 | `End` |
| 1 | `Enter` | 9 | `PageUp` |
| 2 | `Escape` | 10 | `PageDown` |
| 3 | `Tab` | 11 | `Up` |
| 4 | `Backspace` | 12 | `Down` |
| 5 | `Delete` | 13 | `Left` |
| 6 | `Insert` | 14 | `Right` |
| 7 | `Home` | 15 | `Space` |
| 16..39 | `F(1)`..`F(24)` | | |

`Char` MUST be a printable Unicode scalar value: not a control character, not a
surrogate, not `\n` or `\t`. The modifiers mask has no reserved bits in V1; bits
4..7 MUST be 0.

Pointer transitions: `0` enter, `1` leave, `2` move.

Outcome:

```text
u8    ok                   // 1 = Ok, 0 = Err
bytes payload              // if ok == 1
u8    code                 // if ok == 0
string message             // if ok == 0
```

Error codes: `0` denied, `1` not-supported, `2` not-found, `3` invalid,
`4` timeout, `5` cancelled, `6` failed.

## Update

```text
update:
  tree
  u32 effect_count
  effect * effect_count
```

### Tree

```text
tree:
  u32 node_count
  u32 root
  node * node_count

node:
  u32 id
  u8  has_key; u64 key
  u8  kind
  u8  role
  u8  state_flags
  u32 props_mask
  props
  u32 child_count
  u32 child * child_count
```

`id` MUST equal the node's position in the list. `root < node_count`; every child
id is `< node_count`; nodes are pre-order; keys are unique.

Kinds: `0` view, `1` row, `2` column, `3` spacer, `4` text, `5` heading,
`6` button, `7` text-input, `8` table, `9` tabs.

Roles: `0` none, `1` heading, `2` button, `3` textbox, `4` table, `5` row,
`6` columnheader, `7` rowheader, `8` cell, `9` tablist, `10` tab, `11` status.

`state_flags`:

| Bit | Meaning |
| --- | --- |
| 0 | `checked` is present |
| 1 | `checked` value |
| 2 | `expanded` is present |
| 3 | `expanded` value |
| 4 | `selected` is present |
| 5 | `selected` value |
| 6..7 | reserved, MUST be 0 |

A value bit without its presence bit is invalid.

### Props

`props_mask` selects fields; fields are encoded in increasing bit order:

| Bit | Field | Spelling | Default |
| --- | --- | --- | --- |
| 0 | `text` | `string` | absent |
| 1 | `value` | `string` | absent |
| 2 | `label` | `string` | absent |
| 3 | `grow` | `f32` | `0.0` |
| 4 | `shrink` | `f32` | `1.0` |
| 5 | `basis` | `u8` + (`f32` if units) | auto |
| 6 | `padding` | four `f32`: top, right, bottom, left | `0` |
| 7 | `gap` | `f32` | `0.0` |
| 8 | `align` | `u8` | stretch |
| 9 | `justify` | `u8` | start |
| 10 | `wrap` | `bool` | false |
| 11 | `min_width` | `f32` | absent |
| 12 | `min_height` | `f32` | absent |
| 13 | `max_width` | `f32` | absent |
| 14 | `max_height` | `f32` | absent |
| 15 | `disabled` | `bool` | false |
| 16 | `focusable` | `bool` | false |
| 17 | `autofocus` | `bool` | false |
| 18 | `action` | `u32` | absent |
| 19 | `overflow` | `u8` | visible |
| 20..31 | reserved, MUST be 0 |

`basis` tags: `0` auto, `1` units followed by `f32`.

Align: `0` start, `1` center, `2` end, `3` stretch.

Justify: `0` start, `1` center, `2` end, `3` space-between, `4` space-around.

Overflow: `0` visible, `1` clip, `2` scroll.

### Effects

```text
effect:
  u8 kind
  ...
```

| Kind | Value | Fields |
| --- | --- | --- |
| `call` | `0` | `u32 request`, `string op`, `bytes params` |
| `focus` | `1` | `u32 node` |
| `scroll_to` | `2` | `u32 node`, `u8 align` |
| `notify` | `3` | `string text` |
| `clipboard` | `4` | `string text` |
| `dialog` | `5` | `u32 request`, `u8 dialog_kind`, fields |
| `schedule` | `6` | `u32 request`, `u64 after_ms` |
| `navigate` | `7` | `string route` |

Scroll align: `0` start, `1` center, `2` end, `3` nearest.

Dialog kinds and fields:

| Kind | Value | Fields |
| --- | --- | --- |
| `confirm` | `0` | `string title`, `string message` |
| `message` | `1` | `string title`, `string message` |
| `open_file` | `2` | `string title`, `u32 filter_count`, `string` filters |
| `save_file` | `3` | `string title`, `string suggested_name` |

## Manifest

```text
manifest:
  string name
  string version
  string abi
  u32    capabilities
  u32    operation_count
  string operation * operation_count
```

Operations are unique and sorted by the encoder. The decoder rejects duplicates
and an unsorted list, so the manifest has one spelling.

## Limits and validation

The decoder enforces, before trusting a value:

| Check | Failure |
| --- | --- |
| frame length > `max_frame` | `Limit("frame")` |
| `node_count > max_nodes` | `Limit("nodes")` |
| depth > `max_depth` | `Limit("depth")` |
| `child_count > max_children` | `Limit("children")` |
| string length > `max_string` or remaining frame | `Limit("string")` |
| bytes length > remaining frame | `Truncated` |
| `effect_count > max_effects` | `Limit("effects")` |
| `operation_count > max_operations` | `Limit("operations")` |
| list count > remaining frame | `Truncated` |
| unknown enum tag | `InvalidTag { of, tag }` |
| unknown mask bit | `InvalidMask { of, bits }` |
| non-minimal varint | `Overlong` |
| varint overflow | `Overflow` |
| invalid UTF-8 | `Utf8` |
| NaN or infinity | `NonFinite` |
| non-canonical boolean | `InvalidBool` |
| out-of-range node, child, root or state value | `InvalidTree` |
| trailing bytes | `Trailing(n)` |
| wrong wire version | `UnsupportedVersion` |

After decoding, the tree validator applies the semantic rules from
[data.md](data.md#tree): ids, pre-order, root, reachability, cycles, duplicate
keys, kind/child rules, prop applicability, and finite non-negative sizes.

The decoder MUST NOT allocate a list, string or tree based on an unchecked
length. It MUST NOT panic on arbitrary bytes.

## Error taxonomy

```rust
pub enum WireError {
    Truncated,
    Overflow,
    Overlong,
    InvalidTag { of: &'static str, tag: u8 },
    InvalidMask { of: &'static str, bits: u32 },
    InvalidBool(u8),
    Limit { what: &'static str },
    Trailing(usize),
    Utf8,
    NonFinite,
    UnsupportedVersion { found: u16, supported: u16 },
    InvalidTree(TreeError),
}
```

Display and diagnostics are host concerns; the variant is the contract.

## Versioning

- `WIRE_VERSION` is `1`. It changes on any spelling change, including field
  order, tag values or canonical rules.
- A host decodes a known set of wire versions. In V1 it accepts exactly `1`;
  later it may accept `1..=N`.
- Tags are never reused across versions.
- Additive changes (a new prop bit, a new effect kind) are a new wire version and
  a new ABI minor. An old decoder rejects them; that is the intended fail-closed
  behavior.
- Golden files begin with the same frame header, so a golden for another version
  is rejected rather than misread.

## Test vector

A minimal update with a single `view` root, no props, no children and no effects:

```text
01 00        wire version 1
03           update
01           node_count = 1
00           root = 0
00           id = 0
00           no key
00           kind = view
00           role = none
00           state = none
00           props_mask = 0
00           child_count = 0
00           effect_count = 0
```

Full frame: `01000301000000000000000000` (13 bytes). The shared suite carries
larger vectors for every kind, event, effect, dialog and error path; this one is
the smoke test that the header and framing are right.

## Conformance checklist

- [ ] Every tag table is implemented as a closed set; unknown values fail.
- [ ] Varints reject overlong and overflowing encodings.
- [ ] Floats reject NaN/infinity; `-0.0` normalizes.
- [ ] Strings reject invalid UTF-8 and oversize lengths.
- [ ] List counts are checked against the remaining frame before allocation.
- [ ] Trailing bytes are rejected.
- [ ] The decoder never panics on arbitrary input (fuzz target).
- [ ] Encoding a decoded value reproduces the canonical bytes.
- [ ] A frame with a different wire version is rejected before decoding.
- [ ] The minimal vector above decodes and re-encodes identically.
