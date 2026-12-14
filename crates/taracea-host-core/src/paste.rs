//! Paste normalization shared by the textbox hosts.
//!
//! A single-line textbox has no newline semantics, so pasted line breaks become
//! spaces. The cap matches the plain-text clipboard limit in the host contract:
//! anything beyond it is dropped, never partially inserted.

/// Maximum accepted paste size in bytes.
pub const MAX_PASTE: usize = 1024 * 1024;

/// Normalizes pasted text and caps it at [`MAX_PASTE`] on a char boundary.
#[must_use]
pub fn sanitize(text: &str) -> String {
    let normalized = text.replace("\r\n", " ").replace(['\r', '\n'], " ");
    if normalized.len() <= MAX_PASTE {
        return normalized;
    }
    let mut end = MAX_PASTE;
    while !normalized.is_char_boundary(end) {
        end -= 1;
    }
    normalized[..end].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_become_spaces() {
        assert_eq!(sanitize("a\r\nb\nc\rd"), "a b c d");
        assert_eq!(sanitize("plain"), "plain");
    }

    #[test]
    fn the_cap_lands_on_a_char_boundary() {
        let text = "日".repeat(MAX_PASTE);
        let pasted = sanitize(&text);
        assert!(pasted.len() <= MAX_PASTE);
        assert!(pasted.len().is_multiple_of('日'.len_utf8()));
    }
}
