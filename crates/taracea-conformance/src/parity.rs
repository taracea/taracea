//! Cross-host semantic parity projection.
//!
//! The exit criterion for the web phase is that the same app produces the same
//! semantic tree, focus and effects on every host. Layout is deliberately
//! absent: a terminal snaps to cells and a browser snaps to pixels, so
//! geometry legitimately differs. Everything an assistive technology, an
//! embedder or the app can observe must not.
//!
//! The projection reuses the golden tree, adds the host-owned focus and the
//! effect list. Key order in the JSON does not matter; array order does.

use serde_json::{Value, json};
use taracea_core::prelude::*;

use crate::golden;

/// Projects the part of a frame that must be identical across hosts.
#[must_use]
pub fn semantic(tree: &Tree, focus: Option<NodeId>, effects: &Effects) -> Value {
    json!({
        "tree": golden::tree(tree),
        "focus": focus.map(|id| id.0),
        "effects": effects.as_slice().iter().map(golden::effect).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::DemoApp;

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    #[test]
    fn the_projection_carries_tree_focus_and_effects() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let update = app.update_to_tree(Event::context(), &context);
        let value = semantic(&update.tree, Some(NodeId(1)), &update.effects);
        assert_eq!(value["focus"], 1);
        assert_eq!(value["tree"]["root"], 0);
        assert!(value["tree"]["nodes"].is_array());
        assert!(value["effects"].is_array());
    }

    #[test]
    fn geometry_is_not_part_of_the_projection() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let update = app.update_to_tree(Event::context(), &context);
        let value = semantic(&update.tree, None, &update.effects);
        let text = value.to_string();
        assert!(!text.contains("\"rect\""));
        assert!(!text.contains("\"width\""));
        assert_eq!(value["focus"], Value::Null);
    }
}
