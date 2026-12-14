//! Conversions between the wasmtime host types and `taracea-core`.
//!
//! This mirrors the guest conversions in `taracea-abi`. They cannot be shared
//! directly because wit-bindgen generates one set of types for the guest and
//! wasmtime generates another for the host; the WIT file is the contract both
//! sides implement.

use taracea_core as core;

use crate::bindings::taracea::app::types as wit;

/// Converts a core context to the host WIT context.
#[must_use]
pub fn context_to_wit(value: &core::Context) -> wit::Context {
    wit::Context {
        platform: platform_to_wit(value.platform),
        viewport: size_to_wit(value.viewport),
        scale: value.scale,
        theme: theme_to_wit(value.theme),
        host_features: host_features_to_wit(value.host_features),
        color: color_profile_to_wit(value.color),
        cell: value.cell.map(cell_metrics_to_wit),
        reduced_motion: value.reduced_motion,
    }
}

/// Converts a core event to the host WIT event.
#[must_use]
pub fn event_to_wit(value: &core::Event) -> wit::Event {
    wit::Event {
        kind: event_kind_to_wit(value.kind),
        node: value.node.map(|node| node.0),
        key: value.key,
        action: value.action,
        request: value.request,
        payload: event_payload_to_wit(&value.payload),
    }
}

/// Converts a WIT update to a core update.
#[must_use]
pub fn update_from_wit(value: wit::Update) -> core::Update {
    core::Update {
        tree: tree_from_wit(value.tree),
        effects: core::Effects::from(effects_from_wit(value.effects)),
    }
}

fn size_to_wit(value: core::Size) -> wit::Size {
    wit::Size {
        width: value.width,
        height: value.height,
    }
}

fn cell_metrics_to_wit(value: core::CellMetrics) -> wit::CellMetrics {
    wit::CellMetrics {
        width: value.width,
        height: value.height,
    }
}

fn platform_to_wit(value: core::Platform) -> wit::Platform {
    match value {
        core::Platform::Tui => wit::Platform::Tui,
        core::Platform::Web => wit::Platform::Web,
        core::Platform::Desktop => wit::Platform::Desktop,
        core::Platform::Headless => wit::Platform::Headless,
    }
}

fn theme_to_wit(value: core::Theme) -> wit::Theme {
    match value {
        core::Theme::Light => wit::Theme::Light,
        core::Theme::Dark => wit::Theme::Dark,
        core::Theme::Terminal => wit::Theme::Terminal,
    }
}

fn color_profile_to_wit(value: core::ColorProfile) -> wit::ColorProfile {
    match value {
        core::ColorProfile::Mono => wit::ColorProfile::Mono,
        core::ColorProfile::Ansi16 => wit::ColorProfile::Ansi16,
        core::ColorProfile::Ansi256 => wit::ColorProfile::Ansi256,
        core::ColorProfile::Truecolor => wit::ColorProfile::Truecolor,
        core::ColorProfile::Srgb => wit::ColorProfile::Srgb,
    }
}

fn host_features_to_wit(value: core::HostFeatures) -> wit::HostFeatures {
    let mut flags = wit::HostFeatures::empty();
    if value.hover {
        flags |= wit::HostFeatures::HOVER;
    }
    if value.pointer {
        flags |= wit::HostFeatures::POINTER;
    }
    if value.clipboard {
        flags |= wit::HostFeatures::CLIPBOARD;
    }
    if value.dialogs {
        flags |= wit::HostFeatures::DIALOGS;
    }
    if value.screen_reader {
        flags |= wit::HostFeatures::SCREEN_READER;
    }
    flags
}

fn event_kind_to_wit(value: core::EventKind) -> wit::EventKind {
    match value {
        core::EventKind::Activate => wit::EventKind::Activate,
        core::EventKind::Change => wit::EventKind::Change,
        core::EventKind::Submit => wit::EventKind::Submit,
        core::EventKind::Focus => wit::EventKind::Focus,
        core::EventKind::Blur => wit::EventKind::Blur,
        core::EventKind::Key => wit::EventKind::Key,
        core::EventKind::Pointer => wit::EventKind::Pointer,
        core::EventKind::Context => wit::EventKind::Context,
        core::EventKind::Result => wit::EventKind::Result,
    }
}

fn event_payload_to_wit(value: &core::EventPayload) -> wit::EventPayload {
    match value {
        core::EventPayload::None => wit::EventPayload::None,
        core::EventPayload::Text(text) => wit::EventPayload::Text(text.clone()),
        core::EventPayload::Key(chord) => wit::EventPayload::Key(key_chord_to_wit(*chord)),
        core::EventPayload::Pointer(pointer) => {
            wit::EventPayload::Pointer(pointer_event_to_wit(*pointer))
        }
        core::EventPayload::Result(outcome) => wit::EventPayload::Result(outcome_to_wit(outcome)),
    }
}

fn key_chord_to_wit(value: core::KeyChord) -> wit::KeyChord {
    wit::KeyChord {
        code: key_code_to_wit(value.code),
        modifiers: modifiers_to_wit(value.modifiers),
    }
}

fn key_code_to_wit(value: core::KeyCode) -> wit::KeyCode {
    match value {
        core::KeyCode::Char(character) => wit::KeyCode::Char(character),
        core::KeyCode::F(number) => wit::KeyCode::F(number),
        core::KeyCode::Enter => wit::KeyCode::Enter,
        core::KeyCode::Escape => wit::KeyCode::Escape,
        core::KeyCode::Tab => wit::KeyCode::Tab,
        core::KeyCode::Backspace => wit::KeyCode::Backspace,
        core::KeyCode::Delete => wit::KeyCode::Delete,
        core::KeyCode::Insert => wit::KeyCode::Insert,
        core::KeyCode::Home => wit::KeyCode::Home,
        core::KeyCode::End => wit::KeyCode::End,
        core::KeyCode::PageUp => wit::KeyCode::PageUp,
        core::KeyCode::PageDown => wit::KeyCode::PageDown,
        core::KeyCode::Up => wit::KeyCode::Up,
        core::KeyCode::Down => wit::KeyCode::Down,
        core::KeyCode::Left => wit::KeyCode::Left,
        core::KeyCode::Right => wit::KeyCode::Right,
        core::KeyCode::Space => wit::KeyCode::Space,
    }
}

fn modifiers_to_wit(value: core::Modifiers) -> wit::Modifiers {
    let mut flags = wit::Modifiers::empty();
    if value.ctrl {
        flags |= wit::Modifiers::CTRL;
    }
    if value.alt {
        flags |= wit::Modifiers::ALT;
    }
    if value.shift {
        flags |= wit::Modifiers::SHIFT;
    }
    if value.meta {
        flags |= wit::Modifiers::META;
    }
    flags
}

fn pointer_event_to_wit(value: core::PointerEvent) -> wit::PointerEvent {
    wit::PointerEvent {
        transition: pointer_transition_to_wit(value.transition),
        x: value.x,
        y: value.y,
    }
}

fn pointer_transition_to_wit(value: core::PointerTransition) -> wit::PointerTransition {
    match value {
        core::PointerTransition::Enter => wit::PointerTransition::Enter,
        core::PointerTransition::Leave => wit::PointerTransition::Leave,
        core::PointerTransition::Move => wit::PointerTransition::Move,
    }
}

fn outcome_to_wit(value: &core::Outcome) -> wit::Outcome {
    match value {
        core::Outcome::Ok(bytes) => wit::Outcome::Ok(bytes.clone()),
        core::Outcome::Err { code, message } => wit::Outcome::Err(wit::ErrorInfo {
            code: error_code_to_wit(*code),
            message: message.clone(),
        }),
    }
}

fn error_code_to_wit(value: core::ErrorCode) -> wit::ErrorCode {
    match value {
        core::ErrorCode::Denied => wit::ErrorCode::Denied,
        core::ErrorCode::NotSupported => wit::ErrorCode::NotSupported,
        core::ErrorCode::NotFound => wit::ErrorCode::NotFound,
        core::ErrorCode::Invalid => wit::ErrorCode::Invalid,
        core::ErrorCode::Timeout => wit::ErrorCode::Timeout,
        core::ErrorCode::Cancelled => wit::ErrorCode::Cancelled,
        core::ErrorCode::Failed => wit::ErrorCode::Failed,
    }
}

fn tree_from_wit(value: wit::Tree) -> core::Tree {
    core::Tree {
        root: core::NodeId(value.root),
        nodes: value.nodes.into_iter().map(node_from_wit).collect(),
    }
}

fn node_from_wit(value: wit::Node) -> core::Node {
    core::Node {
        id: core::NodeId(value.id),
        key: value.key,
        kind: kind_from_wit(value.kind),
        role: role_from_wit(value.role),
        state: node_state_from_wit(value.state),
        props: props_from_wit(value.props),
        children: value.children.into_iter().map(core::NodeId).collect(),
    }
}

fn kind_from_wit(value: wit::Kind) -> core::Kind {
    match value {
        wit::Kind::Container => core::Kind::Container,
        wit::Kind::Row => core::Kind::Row,
        wit::Kind::Column => core::Kind::Column,
        wit::Kind::Spacer => core::Kind::Spacer,
        wit::Kind::Text => core::Kind::Text,
        wit::Kind::Heading => core::Kind::Heading,
        wit::Kind::Button => core::Kind::Button,
        wit::Kind::Textbox => core::Kind::TextBox,
        wit::Kind::Table => core::Kind::Table,
        wit::Kind::Tablist => core::Kind::TabList,
    }
}

fn role_from_wit(value: wit::Role) -> core::Role {
    match value {
        wit::Role::None => core::Role::None,
        wit::Role::Heading => core::Role::Heading,
        wit::Role::Button => core::Role::Button,
        wit::Role::Textbox => core::Role::TextBox,
        wit::Role::Table => core::Role::Table,
        wit::Role::Row => core::Role::Row,
        wit::Role::Columnheader => core::Role::ColumnHeader,
        wit::Role::Rowheader => core::Role::RowHeader,
        wit::Role::Cell => core::Role::Cell,
        wit::Role::Tablist => core::Role::TabList,
        wit::Role::Tab => core::Role::Tab,
        wit::Role::Status => core::Role::Status,
    }
}

fn node_state_from_wit(value: wit::NodeState) -> core::NodeState {
    core::NodeState {
        checked: value.checked,
        expanded: value.expanded,
        selected: value.selected,
    }
}

fn props_from_wit(value: wit::Props) -> core::Props {
    core::Props {
        text: value.text,
        value: value.value,
        label: value.label,
        action: value.action,
        grow: value.grow,
        shrink: value.shrink,
        basis: basis_from_wit(value.basis),
        padding: thickness_from_wit(value.padding),
        gap: value.gap,
        align: axis_alignment_from_wit(value.align),
        justify: content_alignment_from_wit(value.justify),
        wrap: value.wrap,
        overflow: overflow_from_wit(value.overflow),
        min_width: value.min_width,
        min_height: value.min_height,
        max_width: value.max_width,
        max_height: value.max_height,
        disabled: value.disabled,
        focusable: value.focusable,
        autofocus: value.autofocus,
    }
}

fn basis_from_wit(value: wit::Basis) -> core::Basis {
    match value {
        wit::Basis::Auto => core::Basis::Auto,
        wit::Basis::Units(units) => core::Basis::Units(units),
    }
}

fn thickness_from_wit(value: wit::Thickness) -> core::Thickness {
    core::Thickness {
        top: value.top,
        right: value.right,
        bottom: value.bottom,
        left: value.left,
    }
}

fn axis_alignment_from_wit(value: wit::AxisAlignment) -> core::AxisAlignment {
    match value {
        wit::AxisAlignment::Start => core::AxisAlignment::Start,
        wit::AxisAlignment::Center => core::AxisAlignment::Center,
        wit::AxisAlignment::End => core::AxisAlignment::End,
        wit::AxisAlignment::Stretch => core::AxisAlignment::Stretch,
    }
}

fn content_alignment_from_wit(value: wit::ContentAlignment) -> core::ContentAlignment {
    match value {
        wit::ContentAlignment::Start => core::ContentAlignment::Start,
        wit::ContentAlignment::Center => core::ContentAlignment::Center,
        wit::ContentAlignment::End => core::ContentAlignment::End,
        wit::ContentAlignment::SpaceBetween => core::ContentAlignment::SpaceBetween,
        wit::ContentAlignment::SpaceAround => core::ContentAlignment::SpaceAround,
        wit::ContentAlignment::SpaceEvenly => core::ContentAlignment::SpaceEvenly,
    }
}

fn overflow_from_wit(value: wit::Overflow) -> core::Overflow {
    match value {
        wit::Overflow::Visible => core::Overflow::Visible,
        wit::Overflow::Clip => core::Overflow::Clip,
        wit::Overflow::Scroll => core::Overflow::Scroll,
    }
}

fn effects_from_wit(value: Vec<wit::Effect>) -> Vec<core::Effect> {
    value.into_iter().map(effect_from_wit).collect()
}

fn effect_from_wit(value: wit::Effect) -> core::Effect {
    match value {
        wit::Effect::Call(call) => core::Effect::Call(core::CallRequest {
            request: call.request,
            op: call.op,
            params: call.params,
        }),
        wit::Effect::Focus(node) => core::Effect::Focus(core::NodeId(node)),
        wit::Effect::ScrollTo(scroll) => core::Effect::ScrollTo(core::ScrollRequest {
            node: core::NodeId(scroll.node),
            align: scroll_align_from_wit(scroll.align),
        }),
        wit::Effect::Notify(text) => core::Effect::Notify(text),
        wit::Effect::Clipboard(text) => core::Effect::Clipboard(text),
        wit::Effect::Dialog(dialog) => core::Effect::Dialog(core::DialogEffect {
            request: dialog.request,
            dialog: dialog_request_from_wit(dialog.dialog),
        }),
        wit::Effect::Schedule(schedule) => core::Effect::Schedule(core::ScheduleRequest {
            request: schedule.request,
            after_ms: schedule.after_ms,
        }),
    }
}

fn scroll_align_from_wit(value: wit::ScrollAlign) -> core::ScrollAlign {
    match value {
        wit::ScrollAlign::Start => core::ScrollAlign::Start,
        wit::ScrollAlign::Center => core::ScrollAlign::Center,
        wit::ScrollAlign::End => core::ScrollAlign::End,
        wit::ScrollAlign::Nearest => core::ScrollAlign::Nearest,
    }
}

fn dialog_request_from_wit(value: wit::DialogRequest) -> core::DialogRequest {
    match value {
        wit::DialogRequest::Confirm(text) => core::DialogRequest::Confirm {
            title: text.title,
            message: text.message,
        },
        wit::DialogRequest::Message(text) => core::DialogRequest::Message {
            title: text.title,
            message: text.message,
        },
        wit::DialogRequest::OpenFile(file) => core::DialogRequest::OpenFile {
            title: file.title,
            filters: file.filters,
        },
        wit::DialogRequest::SaveFile(file) => core::DialogRequest::SaveFile {
            title: file.title,
            suggested_name: file.suggested_name,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_maps_platform_and_features() {
        let context = core::Context::new(core::Platform::Web, core::Size::new(800.0, 600.0));
        let wit = context_to_wit(&context);
        assert!(matches!(wit.platform, wit::Platform::Web));
        assert!(wit.host_features.contains(wit::HostFeatures::POINTER));
        assert!(wit.host_features.contains(wit::HostFeatures::SCREEN_READER));
        assert_eq!(wit.viewport.width, 800.0);
    }

    #[test]
    fn key_and_result_events_map() {
        let chord = core::KeyChord::new(core::KeyCode::Char('k')).with_modifiers(core::Modifiers {
            ctrl: true,
            ..core::Modifiers::NONE
        });
        let event = core::Event::key(None, chord);
        let wit = event_to_wit(&event);
        assert!(matches!(wit.kind, wit::EventKind::Key));
        match wit.payload {
            wit::EventPayload::Key(chord) => {
                assert!(matches!(chord.code, wit::KeyCode::Char('k')));
                assert!(chord.modifiers.contains(wit::Modifiers::CTRL));
            }
            _ => panic!("expected a key payload"),
        }

        let result = core::Event {
            kind: core::EventKind::Result,
            node: None,
            key: None,
            action: None,
            request: Some(7),
            payload: core::EventPayload::Result(core::Outcome::Err {
                code: core::ErrorCode::Denied,
                message: "no".to_owned(),
            }),
        };
        let wit = event_to_wit(&result);
        match wit.payload {
            wit::EventPayload::Result(wit::Outcome::Err(info)) => {
                assert!(matches!(info.code, wit::ErrorCode::Denied));
                assert_eq!(info.message, "no");
            }
            _ => panic!("expected an error outcome"),
        }
    }
}
