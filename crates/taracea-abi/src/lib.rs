//! The wire contract between a Taracea app and a host.
//!
//! The tree crosses the sandbox as bytes, never as shared pointers: the app
//! encodes, the host decodes into memory it owns, and each side frees only what
//! it allocated. The format is versioned and bounded, and a host rejects what it
//! cannot validate instead of guessing.
//!
//! ```
//! use taracea_abi::{decode_tree, encode_tree, Limits};
//! use taracea_core::prelude::*;
//!
//! let tree = Column::new().child(Text::new("hola")).build();
//! let bytes = encode_tree(&tree);
//! let decoded = decode_tree(&bytes, &Limits::default()).unwrap();
//! assert_eq!(decoded, tree);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

use std::fmt;

use taracea_core::{Kind, Node, NodeId, Props, Role, Tree, TreeError};

/// The immutable ABI package this crate implements.
pub const ABI: &str = "taracea:ui@1";

/// Version of the byte spelling itself.
///
/// Bumped whenever the rules of the encoding change, independently of the ABI
/// package version.
pub const WIRE_VERSION: u16 = 1;

/// Hard bounds a host applies before decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Maximum number of nodes in a tree.
    pub max_nodes: u32,
    /// Maximum depth from the root.
    pub max_depth: u32,
    /// Maximum payload size in bytes.
    pub max_payload: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_nodes: 4096,
            max_depth: 64,
            max_payload: 1 << 20,
        }
    }
}

/// An error while reading or validating a payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    /// The bytes ended early.
    Truncated,
    /// A varint does not fit in its type.
    Overflow,
    /// A tag does not name a known variant.
    InvalidTag {
        /// The type being decoded.
        of: &'static str,
        /// The offending tag.
        tag: u8,
    },
    /// A host limit was exceeded.
    Limit(&'static str),
    /// Bytes remained after the value.
    Trailing(usize),
    /// A string is not valid UTF-8.
    Utf8,
    /// The decoded tree is structurally invalid.
    Tree(TreeError),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("payload ends early"),
            Self::Overflow => f.write_str("integer does not fit"),
            Self::InvalidTag { of, tag } => write!(f, "unknown {of} tag {tag}"),
            Self::Limit(what) => write!(f, "limit exceeded: {what}"),
            Self::Trailing(bytes) => write!(f, "{bytes} trailing bytes"),
            Self::Utf8 => f.write_str("invalid UTF-8"),
            Self::Tree(error) => write!(f, "invalid tree: {error}"),
        }
    }
}

impl std::error::Error for WireError {}

/// A byte writer with explicit, stable spellings.
#[derive(Clone, Debug, Default)]
pub struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    /// Creates an empty writer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes one byte.
    pub fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    /// Writes a little-endian `u16`.
    pub fn u16(&mut self, value: u16) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// Writes an unsigned LEB128 varint.
    pub fn u32(&mut self, mut value: u32) {
        loop {
            let byte = (value & 0x7f) as u8;
            value >>= 7;
            if value == 0 {
                self.bytes.push(byte);
                return;
            }
            self.bytes.push(byte | 0x80);
        }
    }

    /// Writes a little-endian `f32`.
    pub fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    /// Writes a length-prefixed UTF-8 string.
    pub fn str(&mut self, value: &str) {
        self.u32(u32::try_from(value.len()).expect("string exceeds u32 bytes"));
        self.bytes.extend_from_slice(value.as_bytes());
    }

    /// Writes an optional length-prefixed string.
    pub fn opt_str(&mut self, value: Option<&str>) {
        match value {
            Some(value) => {
                self.u8(1);
                self.str(value);
            }
            None => self.u8(0),
        }
    }

    /// Consumes the writer and returns its bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// A bounds-checked reader.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    /// Creates a reader over a byte slice.
    #[must_use]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    /// Reads one byte.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] at the end of the payload.
    pub fn u8(&mut self) -> Result<u8, WireError> {
        let byte = *self.bytes.get(self.position).ok_or(WireError::Truncated)?;
        self.position += 1;
        Ok(byte)
    }

    /// Reads a little-endian `u16`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] at the end of the payload.
    pub fn u16(&mut self) -> Result<u16, WireError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Reads an unsigned LEB128 varint.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] or [`WireError::Overflow`].
    pub fn u32(&mut self) -> Result<u32, WireError> {
        let mut value = 0_u32;
        let mut shift = 0_u32;
        loop {
            let byte = self.u8()?;
            if shift == 28 && byte > 0x0f {
                return Err(WireError::Overflow);
            }
            value |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
            shift += 7;
            if shift >= 32 {
                return Err(WireError::Overflow);
            }
        }
    }

    /// Reads a little-endian `f32`.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`] at the end of the payload.
    pub fn f32(&mut self) -> Result<f32, WireError> {
        let bytes = self.take(4)?;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a length-prefixed UTF-8 string.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Truncated`], [`WireError::Overflow`] or
    /// [`WireError::Utf8`].
    pub fn str(&mut self) -> Result<&'a str, WireError> {
        let length = self.u32()? as usize;
        let bytes = self.take(length)?;
        std::str::from_utf8(bytes).map_err(|_| WireError::Utf8)
    }

    /// Reads an optional length-prefixed string.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::InvalidTag`] for a flag other than `0` or `1`, plus
    /// the errors of [`Reader::str`].
    pub fn opt_str(&mut self) -> Result<Option<&'a str>, WireError> {
        match self.u8()? {
            0 => Ok(None),
            1 => self.str().map(Some),
            tag => Err(WireError::InvalidTag { of: "option", tag }),
        }
    }

    /// Number of unread bytes.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.position)
    }

    /// Whether the payload is fully consumed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Fails if bytes remain.
    ///
    /// # Errors
    ///
    /// Returns [`WireError::Trailing`].
    pub fn finish(self) -> Result<(), WireError> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(WireError::Trailing(self.remaining()))
        }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], WireError> {
        let end = self
            .position
            .checked_add(length)
            .ok_or(WireError::Overflow)?;
        let bytes = self
            .bytes
            .get(self.position..end)
            .ok_or(WireError::Truncated)?;
        self.position = end;
        Ok(bytes)
    }
}

/// Encodes a tree into the wire format.
///
/// The tree must be valid; invalid trees are rejected by debug assertions.
#[must_use]
pub fn encode_tree(tree: &Tree) -> Vec<u8> {
    debug_assert_eq!(tree.validate(), Ok(()), "encoding an invalid tree");
    let mut writer = Writer::new();
    writer.u16(WIRE_VERSION);
    writer.u32(u32::try_from(tree.nodes.len()).expect("tree exceeds u32 nodes"));
    writer.u32(tree.root.0);
    for node in &tree.nodes {
        writer.u32(node.id.0);
        writer.u8(kind_tag(node.kind));
        writer.u8(role_tag(node.role));
        writer.opt_str(node.props.text.as_deref());
        writer.opt_str(node.props.label.as_deref());
        writer.f32(node.props.grow);
        writer.f32(node.props.padding);
        writer.f32(node.props.gap);
        writer.f32(node.props.min_width);
        writer.f32(node.props.min_height);
        writer.u8(flags(&node.props));
        writer.u32(u32::try_from(node.children.len()).expect("node exceeds u32 children"));
        for child in &node.children {
            writer.u32(child.0);
        }
    }
    writer.into_bytes()
}

/// Decodes and validates a tree.
///
/// # Errors
///
/// Returns [`WireError`] for truncated or trailing bytes, unknown tags, invalid
/// UTF-8, a version mismatch, an exceeded limit or an invalid tree.
pub fn decode_tree(bytes: &[u8], limits: &Limits) -> Result<Tree, WireError> {
    if bytes.len() as u64 > u64::from(limits.max_payload) {
        return Err(WireError::Limit("payload"));
    }
    let mut reader = Reader::new(bytes);
    let version = reader.u16()?;
    if version != WIRE_VERSION {
        return Err(WireError::InvalidTag {
            of: "wire version",
            tag: version as u8,
        });
    }

    let count = reader.u32()?;
    if count == 0 || count > limits.max_nodes {
        return Err(WireError::Limit("nodes"));
    }
    let root = NodeId(reader.u32()?);

    let mut nodes = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let id = NodeId(reader.u32()?);
        let kind = kind_from_tag(reader.u8()?)?;
        let role = role_from_tag(reader.u8()?)?;
        let text = reader.opt_str()?.map(str::to_owned);
        let label = reader.opt_str()?.map(str::to_owned);
        let grow = reader.f32()?;
        let padding = reader.f32()?;
        let gap = reader.f32()?;
        let min_width = reader.f32()?;
        let min_height = reader.f32()?;
        let flags = reader.u8()?;
        let props = Props {
            text,
            label,
            grow,
            padding,
            gap,
            min_width,
            min_height,
            disabled: flags & FLAG_DISABLED != 0,
            focusable: flags & FLAG_FOCUSABLE != 0,
            autofocus: flags & FLAG_AUTOFOCUS != 0,
        };
        let children_count = reader.u32()?;
        if children_count > limits.max_nodes {
            return Err(WireError::Limit("children"));
        }
        let mut children = Vec::with_capacity(children_count as usize);
        for _ in 0..children_count {
            children.push(NodeId(reader.u32()?));
        }
        nodes.push(Node {
            id,
            kind,
            role,
            props,
            children,
        });
    }
    reader.finish()?;

    let tree = Tree { root, nodes };
    tree.validate().map_err(WireError::Tree)?;
    if depth(&tree) > limits.max_depth {
        return Err(WireError::Limit("depth"));
    }
    Ok(tree)
}

const FLAG_DISABLED: u8 = 1 << 0;
const FLAG_FOCUSABLE: u8 = 1 << 1;
const FLAG_AUTOFOCUS: u8 = 1 << 2;

fn flags(props: &Props) -> u8 {
    let mut value = 0;
    if props.disabled {
        value |= FLAG_DISABLED;
    }
    if props.focusable {
        value |= FLAG_FOCUSABLE;
    }
    if props.autofocus {
        value |= FLAG_AUTOFOCUS;
    }
    value
}

fn depth(tree: &Tree) -> u32 {
    let mut maximum = 0;
    let mut stack = vec![(tree.root, 1_u32)];
    while let Some((id, level)) = stack.pop() {
        maximum = maximum.max(level);
        for child in &tree.nodes[id.index()].children {
            stack.push((*child, level + 1));
        }
    }
    maximum
}

fn kind_tag(kind: Kind) -> u8 {
    match kind {
        Kind::View => 1,
        Kind::Row => 2,
        Kind::Column => 3,
        Kind::Spacer => 4,
        Kind::Text => 5,
        Kind::Button => 6,
        Kind::TextInput => 7,
        Kind::Table => 8,
        Kind::Tabs => 9,
        Kind::Heading => 10,
    }
}

fn kind_from_tag(tag: u8) -> Result<Kind, WireError> {
    Ok(match tag {
        1 => Kind::View,
        2 => Kind::Row,
        3 => Kind::Column,
        4 => Kind::Spacer,
        5 => Kind::Text,
        6 => Kind::Button,
        7 => Kind::TextInput,
        8 => Kind::Table,
        9 => Kind::Tabs,
        10 => Kind::Heading,
        tag => return Err(WireError::InvalidTag { of: "kind", tag }),
    })
}

fn role_tag(role: Role) -> u8 {
    match role {
        Role::None => 1,
        Role::Heading => 2,
        Role::Button => 3,
        Role::TextBox => 4,
        Role::Table => 5,
        Role::TabList => 6,
        Role::Status => 7,
    }
}

fn role_from_tag(tag: u8) -> Result<Role, WireError> {
    Ok(match tag {
        1 => Role::None,
        2 => Role::Heading,
        3 => Role::Button,
        4 => Role::TextBox,
        5 => Role::Table,
        6 => Role::TabList,
        7 => Role::Status,
        tag => return Err(WireError::InvalidTag { of: "role", tag }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_core::{Button, Column, Row, Text};

    fn sample() -> Tree {
        Column::new()
            .padding(4.0)
            .gap(2.0)
            .child(Text::heading("Files"))
            .child(Row::new().child(Text::new("a")).child(Button::new("open")))
            .build()
    }

    #[test]
    fn round_trips_a_tree() {
        let tree = sample();
        let bytes = encode_tree(&tree);
        let decoded = decode_tree(&bytes, &Limits::default()).unwrap();
        assert_eq!(decoded, tree);
    }

    #[test]
    fn preserves_flags_and_props() {
        let tree = Text::new("x")
            .label("label")
            .grow(2.0)
            .min_width(10.0)
            .disabled(true)
            .build();
        let decoded = decode_tree(&encode_tree(&tree), &Limits::default()).unwrap();
        let props = &decoded.nodes[0].props;
        assert_eq!(props.label.as_deref(), Some("label"));
        assert!((props.grow - 2.0).abs() < f32::EPSILON);
        assert!(props.disabled);
    }

    #[test]
    fn rejects_trailing_bytes() {
        let mut bytes = encode_tree(&sample());
        bytes.push(0);
        assert!(matches!(
            decode_tree(&bytes, &Limits::default()),
            Err(WireError::Trailing(1))
        ));
    }

    #[test]
    fn rejects_truncated_payloads() {
        let bytes = encode_tree(&sample());
        assert!(matches!(
            decode_tree(&bytes[..bytes.len() - 1], &Limits::default()),
            Err(WireError::Truncated)
        ));
    }

    #[test]
    fn enforces_the_node_limit() {
        let limits = Limits {
            max_nodes: 1,
            ..Limits::default()
        };
        assert!(matches!(
            decode_tree(&encode_tree(&sample()), &limits),
            Err(WireError::Limit("nodes"))
        ));
    }

    #[test]
    fn enforces_the_depth_limit() {
        let limits = Limits {
            max_depth: 1,
            ..Limits::default()
        };
        assert!(matches!(
            decode_tree(&encode_tree(&sample()), &limits),
            Err(WireError::Limit("depth"))
        ));
    }

    #[test]
    fn rejects_unknown_tags() {
        let mut bytes = encode_tree(&sample());
        // version (2) + count (1) + root (1) + id (1): kind tag follows.
        bytes[5] = 0xff;
        assert!(matches!(
            decode_tree(&bytes, &Limits::default()),
            Err(WireError::InvalidTag { of: "kind", .. })
        ));
    }
}
