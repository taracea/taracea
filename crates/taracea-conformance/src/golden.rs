//! The JSON golden projection from `docs/contracts/goldens.md`.
//!
//! This is a test and inspector format. The live ABI is typed WIT; no host
//! decodes this JSON in place of the component contract.

use serde_json::{Value, json};
use taracea_core::prelude::*;
use taracea_layout::{Layout as Geometry, Rect, SnappedLayout, SnappedRect, TextLine};

/// The ABI family carried by every golden envelope.
pub const ABI: &str = taracea::ABI;

/// Wraps one typed value in the golden envelope.
#[must_use]
pub fn envelope(kind: &str, value: Value) -> Value {
    json!({
        "abi": ABI,
        "kind": kind,
        "value": value,
    })
}

/// Projects one update.
#[must_use]
pub fn update(value: &Update) -> Value {
    json!({
        "tree": tree(&value.tree),
        "effects": value.effects.as_slice().iter().map(effect).collect::<Vec<_>>(),
    })
}

/// Projects one update inside the envelope.
#[must_use]
pub fn update_envelope(value: &Update) -> Value {
    envelope("update", update(value))
}

/// Projects one tree.
#[must_use]
pub fn tree(value: &Tree) -> Value {
    json!({
        "root": value.root.0,
        "nodes": value.nodes.iter().map(node).collect::<Vec<_>>(),
    })
}

/// Projects logical geometry with its pixel and cell snaps.
#[must_use]
pub fn layout(
    logical: &Geometry,
    pixels: &SnappedLayout,
    cells: &SnappedLayout,
    scale: f32,
    cell: CellMetrics,
) -> Value {
    json!({
        "viewport": {
            "width": geometry(logical.viewport.width),
            "height": geometry(logical.viewport.height),
        },
        "rects": logical.rects.iter().map(rect).collect::<Vec<_>>(),
        "text": logical.text.iter().map(|block| json!({
            "node": block.node.0,
            "overflow": block.overflow,
            "lines": block.lines.iter().map(text_line).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "pixels": {
            "scale": geometry(scale),
            "rects": pixels.rects.iter().map(snapped_rect).collect::<Vec<_>>(),
            "text": pixels.text.iter().map(|block| json!({
                "node": block.node.0,
                "overflow": block.overflow,
                "lines": block.lines.iter().map(|line| json!({
                    "byte_start": line.byte_start,
                    "byte_end": line.byte_end,
                    "rect": snapped_rect(&line.rect),
                    "baseline": line.baseline,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        },
        "cells": {
            "cell": { "width": geometry(cell.width), "height": geometry(cell.height) },
            "rects": cells.rects.iter().map(snapped_rect).collect::<Vec<_>>(),
            "text": cells.text.iter().map(|block| json!({
                "node": block.node.0,
                "overflow": block.overflow,
                "lines": block.lines.iter().map(|line| json!({
                    "byte_start": line.byte_start,
                    "byte_end": line.byte_end,
                    "rect": snapped_rect(&line.rect),
                    "baseline": line.baseline,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        },
    })
}

/// Projects one logical rectangle.
#[must_use]
pub fn rect(value: &Rect) -> Value {
    json!({
        "x": geometry(value.x),
        "y": geometry(value.y),
        "width": geometry(value.width),
        "height": geometry(value.height),
    })
}

fn snapped_rect(value: &SnappedRect) -> Value {
    json!({
        "x": value.x,
        "y": value.y,
        "width": value.width,
        "height": value.height,
    })
}

fn text_line(value: &TextLine) -> Value {
    json!({
        "byte_start": value.byte_start,
        "byte_end": value.byte_end,
        "rect": rect(&value.rect),
        "baseline": geometry(value.baseline),
    })
}

/// Projects one node.
#[must_use]
pub fn node(value: &Node) -> Value {
    json!({
        "id": value.id.0,
        "key": key(value.key),
        "kind": value.kind.as_str(),
        "role": value.role.as_str(),
        "state": {
            "checked": value.state.checked,
            "expanded": value.state.expanded,
            "selected": value.state.selected,
        },
        "props": props(&value.props),
        "children": value.children.iter().map(|child| child.0).collect::<Vec<_>>(),
    })
}

/// Projects one props record.
#[must_use]
pub fn props(value: &Props) -> Value {
    json!({
        "text": value.text,
        "value": value.value,
        "label": value.label,
        "action": value.action,
        "grow": float(value.grow),
        "shrink": float(value.shrink),
        "basis": basis(value.basis),
        "padding": {
            "top": float(value.padding.top),
            "right": float(value.padding.right),
            "bottom": float(value.padding.bottom),
            "left": float(value.padding.left),
        },
        "gap": float(value.gap),
        "align": value.align.as_str(),
        "justify": value.justify.as_str(),
        "wrap": value.wrap,
        "overflow": value.overflow.as_str(),
        "min-width": value.min_width.map(float),
        "min-height": value.min_height.map(float),
        "max-width": value.max_width.map(float),
        "max-height": value.max_height.map(float),
        "disabled": value.disabled,
        "focusable": value.focusable,
        "autofocus": value.autofocus,
    })
}

/// Projects one effect.
#[must_use]
pub fn effect(value: &Effect) -> Value {
    match value {
        Effect::Call(call) => json!({
            "call": {
                "request": call.request,
                "op": call.op,
                "params": base64(&call.params),
            },
        }),
        Effect::Focus(node) => json!({ "focus": node.0 }),
        Effect::ScrollTo(scroll) => json!({
            "scroll-to": {
                "node": scroll.node.0,
                "align": scroll.align.as_str(),
            },
        }),
        Effect::Notify(text) => json!({ "notify": text }),
        Effect::Clipboard(text) => json!({ "clipboard": text }),
        Effect::Dialog(dialog) => json!({
            "dialog": {
                "request": dialog.request,
                "dialog": dialog_request(&dialog.dialog),
            },
        }),
        Effect::Schedule(schedule) => json!({
            "schedule": {
                "request": schedule.request,
                "after-ms": schedule.after_ms,
            },
        }),
    }
}

/// Projects one event.
#[must_use]
pub fn event(value: &Event) -> Value {
    json!({
        "kind": value.kind.as_str(),
        "node": value.node.map(|node| node.0),
        "key": key(value.key),
        "action": value.action,
        "request": value.request,
        "payload": event_payload(&value.payload),
    })
}

/// Projects one event inside the envelope.
#[must_use]
pub fn event_envelope(value: &Event) -> Value {
    envelope("event", event(value))
}

/// Projects one context.
#[must_use]
pub fn context(value: &Context) -> Value {
    json!({
        "platform": value.platform.as_str(),
        "viewport": {
            "width": float(value.viewport.width),
            "height": float(value.viewport.height),
        },
        "scale": float(value.scale),
        "theme": value.theme.as_str(),
        "host-features": host_features(value.host_features),
        "color": value.color.as_str(),
        "cell": value.cell.map(|cell| json!({
            "width": float(cell.width),
            "height": float(cell.height),
        })),
        "reduced-motion": value.reduced_motion,
    })
}

/// Projects one context inside the envelope.
#[must_use]
pub fn context_envelope(value: &Context) -> Value {
    envelope("context", context(value))
}

fn basis(value: Basis) -> Value {
    match value {
        Basis::Auto => json!({ "auto": null }),
        Basis::Units(units) => json!({ "units": float(units) }),
    }
}

fn key(value: Option<u64>) -> Value {
    match value {
        Some(key) if key > (1_u64 << 53) - 1 => Value::String(key.to_string()),
        Some(key) => json!(key),
        None => Value::Null,
    }
}

fn host_features(value: HostFeatures) -> Value {
    let mut features = Vec::new();
    if value.hover {
        features.push("hover");
    }
    if value.pointer {
        features.push("pointer");
    }
    if value.clipboard {
        features.push("clipboard");
    }
    if value.dialogs {
        features.push("dialogs");
    }
    if value.screen_reader {
        features.push("screen-reader");
    }
    json!(features)
}

fn event_payload(value: &EventPayload) -> Value {
    match value {
        EventPayload::None => json!({ "none": null }),
        EventPayload::Text(text) => json!({ "text": text }),
        EventPayload::Key(chord) => json!({
            "key": {
                "code": key_code(chord.code),
                "modifiers": modifiers(chord.modifiers),
            },
        }),
        EventPayload::Pointer(pointer) => json!({
            "pointer": {
                "transition": pointer.transition.as_str(),
                "x": float(pointer.x),
                "y": float(pointer.y),
            },
        }),
        EventPayload::Result(outcome) => json!({ "result": outcome_json(outcome) }),
    }
}

fn key_code(value: KeyCode) -> Value {
    match value {
        KeyCode::Char(character) => json!({ "char": character.to_string() }),
        KeyCode::F(number) => json!({ "f": number }),
        other => json!({ other.as_str(): null }),
    }
}

fn modifiers(value: Modifiers) -> Value {
    let mut held = Vec::new();
    if value.ctrl {
        held.push("ctrl");
    }
    if value.alt {
        held.push("alt");
    }
    if value.shift {
        held.push("shift");
    }
    if value.meta {
        held.push("meta");
    }
    json!(held)
}

fn outcome_json(value: &Outcome) -> Value {
    match value {
        Outcome::Ok(payload) => json!({ "ok": base64(payload) }),
        Outcome::Err { code, message } => json!({
            "err": {
                "code": code.as_str(),
                "message": message,
            },
        }),
    }
}

fn dialog_request(value: &DialogRequest) -> Value {
    match value {
        DialogRequest::Confirm { title, message } => json!({
            "confirm": { "title": title, "message": message },
        }),
        DialogRequest::Message { title, message } => json!({
            "message": { "title": title, "message": message },
        }),
        DialogRequest::OpenFile { title, filters } => json!({
            "open-file": { "title": title, "filters": filters },
        }),
        DialogRequest::SaveFile {
            title,
            suggested_name,
        } => json!({
            "save-file": {
                "title": title,
                "suggested-name": suggested_name,
            },
        }),
    }
}

fn float(value: f32) -> f64 {
    if value == 0.0 { 0.0 } else { f64::from(value) }
}

/// Golden geometry is rounded to a thousandth of a logical unit so that f32
/// artifacts do not make a golden depend on the serializer.
fn geometry(value: f32) -> f64 {
    (f64::from(value) * 1000.0).round() / 1000.0
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = *chunk.get(1).unwrap_or(&0);
        let third = *chunk.get(2).unwrap_or(&0);
        let value = (u32::from(first) << 16) | (u32::from(second) << 8) | u32::from(third);
        output.push(TABLE[((value >> 18) & 63) as usize] as char);
        output.push(TABLE[((value >> 12) & 63) as usize] as char);
        output.push(if chunk.len() > 1 {
            TABLE[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            TABLE[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::DemoApp;

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    #[test]
    fn envelope_carries_the_abi_and_kind() {
        let value = envelope("tree", json!({}));
        assert_eq!(value["abi"], ABI);
        assert_eq!(value["kind"], "tree");
    }

    #[test]
    fn projects_a_full_update() {
        let context = context();
        let app = DemoApp::init(&context);
        let update = Update::new(app.view(&context).build(), Effects::none());
        let value = update_envelope(&update);
        assert_eq!(value["abi"], "taracea:app/guest@1");
        assert_eq!(value["kind"], "update");
        assert_eq!(value["value"]["tree"]["root"], 0);
        assert_eq!(value["value"]["tree"]["nodes"][0]["kind"], "column");
        assert_eq!(
            value["value"]["tree"]["nodes"][0]["props"]["padding"]["top"],
            8.0
        );
    }

    #[test]
    fn projects_effects_with_base64_bytes() {
        let effect_value = Effect::call(1, "fs.list", b"hi".to_vec());
        let value = effect(&effect_value);
        assert_eq!(value["call"]["request"], 1);
        assert_eq!(value["call"]["op"], "fs.list");
        assert_eq!(value["call"]["params"], "aGk=");
    }

    #[test]
    fn projects_a_key_event() {
        let chord = KeyChord::new(KeyCode::Char('k')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        let event_value = Event::key(None, chord);
        let value = event(&event_value);
        assert_eq!(value["kind"], "key");
        assert_eq!(value["payload"]["key"]["code"]["char"], "k");
        assert_eq!(value["payload"]["key"]["modifiers"][0], "ctrl");
    }

    #[test]
    fn normalizes_negative_zero() {
        assert_eq!(float(-0.0), 0.0);
    }

    #[test]
    fn large_keys_are_decimal_strings() {
        let tree = Element::new(Kind::Text).key((1_u64 << 53) + 1).build();
        let value = node(&tree.nodes[0]);
        assert_eq!(value["key"], "9007199254740993");
    }
}

#[cfg(test)]
mod golden_files {
    use super::*;
    use crate::app::{ACTION_REFRESH, DemoApp};
    use std::path::PathBuf;
    use taracea_layout::{LayoutRequest, MonospaceMetrics, compute, snap_cells, snap_pixels};

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    fn path(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("goldens")
            .join(name)
    }

    fn check(name: &str, actual: &Value) {
        let file = path(name);
        if std::env::var_os("UPDATE_GOLDENS").is_some() {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let mut text = serde_json::to_string_pretty(actual).unwrap();
            text.push('\n');
            std::fs::write(&file, text).unwrap();
        }
        let expected: Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(actual, &expected, "golden {name} is stale");
    }

    #[test]
    fn demo_initial_matches_golden() {
        let context = context();
        let app = DemoApp::init(&context);
        let update = Update::new(app.view(&context).build(), Effects::none());
        check("demo-initial.json", &update_envelope(&update));
    }

    #[test]
    fn demo_refresh_matches_golden() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let event = Event::activate(NodeId(3)).with_action(ACTION_REFRESH);
        let update = app.update_to_tree(event, &context);
        check("demo-refresh.json", &update_envelope(&update));
    }

    #[test]
    fn demo_geometry_matches_golden() {
        let context = context();
        let app = DemoApp::init(&context);
        let tree = app.view(&context).build();
        let cell = CellMetrics::new(8.0, 16.0);
        let metrics = MonospaceMetrics::new(cell).with_baseline(12.8);
        let logical = compute(LayoutRequest {
            tree: &tree,
            viewport: context.viewport,
            metrics: &metrics,
        })
        .unwrap();
        let pixels = snap_pixels(&logical, 2.0).unwrap();
        let cells = snap_cells(&logical, &tree, cell).unwrap();
        check(
            "demo-layout.json",
            &envelope("layout", layout(&logical, &pixels, &cells, 2.0, cell)),
        );
    }
}
