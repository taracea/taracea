//! Conversions between the generated WIT types and `taracea-core` types.
//!
//! This mirrors `taracea-abi`'s conversions: `wit-bindgen` generates a distinct
//! Rust `types` module for the host world, even though the WIT package is the
//! same. Keep both copies in sync when the app contract changes.
//!
//! The WIT world is the boundary; core types are the Rust API. Every conversion
//! is total because both sides are closed sets.

#![allow(dead_code)]

use taracea_core as core;

use crate::types;

/// Converts a WIT context to a core context.
#[must_use]
pub fn context_from_wit(value: types::Context) -> core::Context {
    core::Context {
        platform: platform_from_wit(value.platform),
        viewport: size_from_wit(value.viewport),
        scale: value.scale,
        theme: theme_from_wit(value.theme),
        host_features: host_features_from_wit(value.host_features),
        color: color_profile_from_wit(value.color),
        cell: value.cell.map(cell_metrics_from_wit),
        reduced_motion: value.reduced_motion,
    }
}

/// Converts a core context to a WIT context.
#[must_use]
pub fn context_to_wit(value: &core::Context) -> types::Context {
    types::Context {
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

/// Converts a WIT event to a core event.
#[must_use]
pub fn event_from_wit(value: types::Event) -> core::Event {
    core::Event {
        kind: event_kind_from_wit(value.kind),
        node: value.node.map(core::NodeId),
        key: value.key,
        action: value.action,
        request: value.request,
        payload: event_payload_from_wit(value.payload),
    }
}

/// Converts a core event to a WIT event.
#[must_use]
pub fn event_to_wit(value: &core::Event) -> types::Event {
    types::Event {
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
pub fn update_from_wit(value: types::Update) -> core::Update {
    core::Update {
        tree: tree_from_wit(value.tree),
        effects: core::Effects::from(effects_from_wit(value.effects)),
    }
}

/// Converts a core update to a WIT update.
#[must_use]
pub fn update_to_wit(value: &core::Update) -> types::Update {
    types::Update {
        tree: tree_to_wit(&value.tree),
        effects: effects_to_wit(&value.effects),
    }
}

/// Converts a WIT tree to a core tree.
#[must_use]
pub fn tree_from_wit(value: types::Tree) -> core::Tree {
    core::Tree {
        root: core::NodeId(value.root),
        nodes: value.nodes.into_iter().map(node_from_wit).collect(),
    }
}

/// Converts a core tree to a WIT tree.
#[must_use]
pub fn tree_to_wit(value: &core::Tree) -> types::Tree {
    types::Tree {
        root: value.root.0,
        nodes: value.nodes.iter().map(node_to_wit).collect(),
    }
}

/// Converts a WIT node to a core node.
#[must_use]
pub fn node_from_wit(value: types::Node) -> core::Node {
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

/// Converts a core node to a WIT node.
#[must_use]
pub fn node_to_wit(value: &core::Node) -> types::Node {
    types::Node {
        id: value.id.0,
        key: value.key,
        kind: kind_to_wit(value.kind),
        role: role_to_wit(value.role),
        state: node_state_to_wit(value.state),
        props: props_to_wit(&value.props),
        children: value.children.iter().map(|child| child.0).collect(),
    }
}

/// Converts WIT props to core props.
#[must_use]
pub fn props_from_wit(value: types::Props) -> core::Props {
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

/// Converts core props to WIT props.
#[must_use]
pub fn props_to_wit(value: &core::Props) -> types::Props {
    types::Props {
        text: value.text.clone(),
        value: value.value.clone(),
        label: value.label.clone(),
        action: value.action,
        grow: value.grow,
        shrink: value.shrink,
        basis: basis_to_wit(value.basis),
        padding: thickness_to_wit(value.padding),
        gap: value.gap,
        align: axis_alignment_to_wit(value.align),
        justify: content_alignment_to_wit(value.justify),
        wrap: value.wrap,
        overflow: overflow_to_wit(value.overflow),
        min_width: value.min_width,
        min_height: value.min_height,
        max_width: value.max_width,
        max_height: value.max_height,
        disabled: value.disabled,
        focusable: value.focusable,
        autofocus: value.autofocus,
    }
}

/// Converts a WIT effect list to core effects.
#[must_use]
pub fn effects_from_wit(value: Vec<types::Effect>) -> Vec<core::Effect> {
    value.into_iter().map(effect_from_wit).collect()
}

/// Converts core effects to a WIT effect list.
#[must_use]
pub fn effects_to_wit(value: &core::Effects) -> Vec<types::Effect> {
    value.as_slice().iter().map(effect_to_wit).collect()
}

/// Converts a WIT effect to a core effect.
#[must_use]
pub fn effect_from_wit(value: types::Effect) -> core::Effect {
    match value {
        types::Effect::Call(call) => core::Effect::Call(core::CallRequest {
            request: call.request,
            op: call.op,
            params: call.params,
        }),
        types::Effect::Focus(node) => core::Effect::Focus(core::NodeId(node)),
        types::Effect::ScrollTo(scroll) => core::Effect::ScrollTo(core::ScrollRequest {
            node: core::NodeId(scroll.node),
            align: scroll_align_from_wit(scroll.align),
        }),
        types::Effect::Notify(text) => core::Effect::Notify(text),
        types::Effect::Clipboard(text) => core::Effect::Clipboard(text),
        types::Effect::Dialog(dialog) => core::Effect::Dialog(core::DialogEffect {
            request: dialog.request,
            dialog: dialog_request_from_wit(dialog.dialog),
        }),
        types::Effect::Schedule(schedule) => core::Effect::Schedule(core::ScheduleRequest {
            request: schedule.request,
            after_ms: schedule.after_ms,
        }),
    }
}

/// Converts a core effect to a WIT effect.
#[must_use]
pub fn effect_to_wit(value: &core::Effect) -> types::Effect {
    match value {
        core::Effect::Call(call) => types::Effect::Call(types::CallRequest {
            request: call.request,
            op: call.op.clone(),
            params: call.params.clone(),
        }),
        core::Effect::Focus(node) => types::Effect::Focus(node.0),
        core::Effect::ScrollTo(scroll) => types::Effect::ScrollTo(types::ScrollRequest {
            node: scroll.node.0,
            align: scroll_align_to_wit(scroll.align),
        }),
        core::Effect::Notify(text) => types::Effect::Notify(text.clone()),
        core::Effect::Clipboard(text) => types::Effect::Clipboard(text.clone()),
        core::Effect::Dialog(dialog) => types::Effect::Dialog(types::DialogEffect {
            request: dialog.request,
            dialog: dialog_request_to_wit(&dialog.dialog),
        }),
        core::Effect::Schedule(schedule) => types::Effect::Schedule(types::ScheduleRequest {
            request: schedule.request,
            after_ms: schedule.after_ms,
        }),
    }
}

/// Converts a WIT outcome to a core outcome.
#[must_use]
pub fn outcome_from_wit(value: types::Outcome) -> core::Outcome {
    match value {
        types::Outcome::Ok(bytes) => core::Outcome::Ok(bytes),
        types::Outcome::Err(info) => core::Outcome::Err {
            code: error_code_from_wit(info.code),
            message: info.message,
        },
    }
}

/// Converts a core outcome to a WIT outcome.
#[must_use]
pub fn outcome_to_wit(value: &core::Outcome) -> types::Outcome {
    match value {
        core::Outcome::Ok(bytes) => types::Outcome::Ok(bytes.clone()),
        core::Outcome::Err { code, message } => types::Outcome::Err(types::ErrorInfo {
            code: error_code_to_wit(*code),
            message: message.clone(),
        }),
    }
}

/// Converts a WIT dialog request to a core dialog request.
#[must_use]
pub fn dialog_request_from_wit(value: types::DialogRequest) -> core::DialogRequest {
    match value {
        types::DialogRequest::Confirm(text) => core::DialogRequest::Confirm {
            title: text.title,
            message: text.message,
        },
        types::DialogRequest::Message(text) => core::DialogRequest::Message {
            title: text.title,
            message: text.message,
        },
        types::DialogRequest::OpenFile(file) => core::DialogRequest::OpenFile {
            title: file.title,
            filters: file.filters,
        },
        types::DialogRequest::SaveFile(file) => core::DialogRequest::SaveFile {
            title: file.title,
            suggested_name: file.suggested_name,
        },
    }
}

/// Converts a core dialog request to a WIT dialog request.
#[must_use]
pub fn dialog_request_to_wit(value: &core::DialogRequest) -> types::DialogRequest {
    match value {
        core::DialogRequest::Confirm { title, message } => {
            types::DialogRequest::Confirm(types::DialogText {
                title: title.clone(),
                message: message.clone(),
            })
        }
        core::DialogRequest::Message { title, message } => {
            types::DialogRequest::Message(types::DialogText {
                title: title.clone(),
                message: message.clone(),
            })
        }
        core::DialogRequest::OpenFile { title, filters } => {
            types::DialogRequest::OpenFile(types::DialogOpenFile {
                title: title.clone(),
                filters: filters.clone(),
            })
        }
        core::DialogRequest::SaveFile {
            title,
            suggested_name,
        } => types::DialogRequest::SaveFile(types::DialogSaveFile {
            title: title.clone(),
            suggested_name: suggested_name.clone(),
        }),
    }
}

fn size_from_wit(value: types::Size) -> core::Size {
    core::Size {
        width: value.width,
        height: value.height,
    }
}

pub fn size_to_wit(value: core::Size) -> types::Size {
    types::Size {
        width: value.width,
        height: value.height,
    }
}

fn cell_metrics_from_wit(value: types::CellMetrics) -> core::CellMetrics {
    core::CellMetrics {
        width: value.width,
        height: value.height,
    }
}

fn cell_metrics_to_wit(value: core::CellMetrics) -> types::CellMetrics {
    types::CellMetrics {
        width: value.width,
        height: value.height,
    }
}

fn node_state_from_wit(value: types::NodeState) -> core::NodeState {
    core::NodeState {
        checked: value.checked,
        expanded: value.expanded,
        selected: value.selected,
    }
}

fn node_state_to_wit(value: core::NodeState) -> types::NodeState {
    types::NodeState {
        checked: value.checked,
        expanded: value.expanded,
        selected: value.selected,
    }
}

fn thickness_from_wit(value: types::Thickness) -> core::Thickness {
    core::Thickness {
        top: value.top,
        right: value.right,
        bottom: value.bottom,
        left: value.left,
    }
}

fn thickness_to_wit(value: core::Thickness) -> types::Thickness {
    types::Thickness {
        top: value.top,
        right: value.right,
        bottom: value.bottom,
        left: value.left,
    }
}

fn host_features_from_wit(value: types::HostFeatures) -> core::HostFeatures {
    core::HostFeatures {
        hover: value.contains(types::HostFeatures::HOVER),
        pointer: value.contains(types::HostFeatures::POINTER),
        clipboard: value.contains(types::HostFeatures::CLIPBOARD),
        dialogs: value.contains(types::HostFeatures::DIALOGS),
        screen_reader: value.contains(types::HostFeatures::SCREEN_READER),
    }
}

fn host_features_to_wit(value: core::HostFeatures) -> types::HostFeatures {
    let mut flags = types::HostFeatures::empty();
    if value.hover {
        flags |= types::HostFeatures::HOVER;
    }
    if value.pointer {
        flags |= types::HostFeatures::POINTER;
    }
    if value.clipboard {
        flags |= types::HostFeatures::CLIPBOARD;
    }
    if value.dialogs {
        flags |= types::HostFeatures::DIALOGS;
    }
    if value.screen_reader {
        flags |= types::HostFeatures::SCREEN_READER;
    }
    flags
}

fn modifiers_from_wit(value: types::Modifiers) -> core::Modifiers {
    core::Modifiers {
        ctrl: value.contains(types::Modifiers::CTRL),
        alt: value.contains(types::Modifiers::ALT),
        shift: value.contains(types::Modifiers::SHIFT),
        meta: value.contains(types::Modifiers::META),
    }
}

fn modifiers_to_wit(value: core::Modifiers) -> types::Modifiers {
    let mut flags = types::Modifiers::empty();
    if value.ctrl {
        flags |= types::Modifiers::CTRL;
    }
    if value.alt {
        flags |= types::Modifiers::ALT;
    }
    if value.shift {
        flags |= types::Modifiers::SHIFT;
    }
    if value.meta {
        flags |= types::Modifiers::META;
    }
    flags
}

fn key_chord_from_wit(value: types::KeyChord) -> core::KeyChord {
    core::KeyChord {
        code: key_code_from_wit(value.code),
        modifiers: modifiers_from_wit(value.modifiers),
    }
}

fn key_chord_to_wit(value: core::KeyChord) -> types::KeyChord {
    types::KeyChord {
        code: key_code_to_wit(value.code),
        modifiers: modifiers_to_wit(value.modifiers),
    }
}

fn pointer_event_from_wit(value: types::PointerEvent) -> core::PointerEvent {
    core::PointerEvent {
        transition: pointer_transition_from_wit(value.transition),
        x: value.x,
        y: value.y,
    }
}

fn pointer_event_to_wit(value: core::PointerEvent) -> types::PointerEvent {
    types::PointerEvent {
        transition: pointer_transition_to_wit(value.transition),
        x: value.x,
        y: value.y,
    }
}

fn event_payload_from_wit(value: types::EventPayload) -> core::EventPayload {
    match value {
        types::EventPayload::None => core::EventPayload::None,
        types::EventPayload::Text(text) => core::EventPayload::Text(text),
        types::EventPayload::Key(chord) => core::EventPayload::Key(key_chord_from_wit(chord)),
        types::EventPayload::Pointer(pointer) => {
            core::EventPayload::Pointer(pointer_event_from_wit(pointer))
        }
        types::EventPayload::Result(outcome) => {
            core::EventPayload::Result(outcome_from_wit(outcome))
        }
    }
}

fn event_payload_to_wit(value: &core::EventPayload) -> types::EventPayload {
    match value {
        core::EventPayload::None => types::EventPayload::None,
        core::EventPayload::Text(text) => types::EventPayload::Text(text.clone()),
        core::EventPayload::Key(chord) => types::EventPayload::Key(key_chord_to_wit(*chord)),
        core::EventPayload::Pointer(pointer) => {
            types::EventPayload::Pointer(pointer_event_to_wit(*pointer))
        }
        core::EventPayload::Result(outcome) => types::EventPayload::Result(outcome_to_wit(outcome)),
    }
}

fn platform_from_wit(value: types::Platform) -> core::Platform {
    match value {
        types::Platform::Tui => core::Platform::Tui,
        types::Platform::Web => core::Platform::Web,
        types::Platform::Desktop => core::Platform::Desktop,
        types::Platform::Headless => core::Platform::Headless,
    }
}

fn platform_to_wit(value: core::Platform) -> types::Platform {
    match value {
        core::Platform::Tui => types::Platform::Tui,
        core::Platform::Web => types::Platform::Web,
        core::Platform::Desktop => types::Platform::Desktop,
        core::Platform::Headless => types::Platform::Headless,
    }
}

fn theme_from_wit(value: types::Theme) -> core::Theme {
    match value {
        types::Theme::Light => core::Theme::Light,
        types::Theme::Dark => core::Theme::Dark,
        types::Theme::Terminal => core::Theme::Terminal,
    }
}

pub fn theme_to_wit(value: core::Theme) -> types::Theme {
    match value {
        core::Theme::Light => types::Theme::Light,
        core::Theme::Dark => types::Theme::Dark,
        core::Theme::Terminal => types::Theme::Terminal,
    }
}

fn color_profile_from_wit(value: types::ColorProfile) -> core::ColorProfile {
    match value {
        types::ColorProfile::Mono => core::ColorProfile::Mono,
        types::ColorProfile::Ansi16 => core::ColorProfile::Ansi16,
        types::ColorProfile::Ansi256 => core::ColorProfile::Ansi256,
        types::ColorProfile::Truecolor => core::ColorProfile::Truecolor,
        types::ColorProfile::Srgb => core::ColorProfile::Srgb,
    }
}

pub fn color_profile_to_wit(value: core::ColorProfile) -> types::ColorProfile {
    match value {
        core::ColorProfile::Mono => types::ColorProfile::Mono,
        core::ColorProfile::Ansi16 => types::ColorProfile::Ansi16,
        core::ColorProfile::Ansi256 => types::ColorProfile::Ansi256,
        core::ColorProfile::Truecolor => types::ColorProfile::Truecolor,
        core::ColorProfile::Srgb => types::ColorProfile::Srgb,
    }
}

fn kind_from_wit(value: types::Kind) -> core::Kind {
    match value {
        types::Kind::Container => core::Kind::Container,
        types::Kind::Row => core::Kind::Row,
        types::Kind::Column => core::Kind::Column,
        types::Kind::Spacer => core::Kind::Spacer,
        types::Kind::Text => core::Kind::Text,
        types::Kind::Heading => core::Kind::Heading,
        types::Kind::Button => core::Kind::Button,
        types::Kind::Textbox => core::Kind::TextBox,
        types::Kind::Table => core::Kind::Table,
        types::Kind::Tablist => core::Kind::TabList,
    }
}

fn kind_to_wit(value: core::Kind) -> types::Kind {
    match value {
        core::Kind::Container => types::Kind::Container,
        core::Kind::Row => types::Kind::Row,
        core::Kind::Column => types::Kind::Column,
        core::Kind::Spacer => types::Kind::Spacer,
        core::Kind::Text => types::Kind::Text,
        core::Kind::Heading => types::Kind::Heading,
        core::Kind::Button => types::Kind::Button,
        core::Kind::TextBox => types::Kind::Textbox,
        core::Kind::Table => types::Kind::Table,
        core::Kind::TabList => types::Kind::Tablist,
    }
}

fn role_from_wit(value: types::Role) -> core::Role {
    match value {
        types::Role::None => core::Role::None,
        types::Role::Heading => core::Role::Heading,
        types::Role::Button => core::Role::Button,
        types::Role::Textbox => core::Role::TextBox,
        types::Role::Table => core::Role::Table,
        types::Role::Row => core::Role::Row,
        types::Role::Columnheader => core::Role::ColumnHeader,
        types::Role::Rowheader => core::Role::RowHeader,
        types::Role::Cell => core::Role::Cell,
        types::Role::Tablist => core::Role::TabList,
        types::Role::Tab => core::Role::Tab,
        types::Role::Status => core::Role::Status,
    }
}

fn role_to_wit(value: core::Role) -> types::Role {
    match value {
        core::Role::None => types::Role::None,
        core::Role::Heading => types::Role::Heading,
        core::Role::Button => types::Role::Button,
        core::Role::TextBox => types::Role::Textbox,
        core::Role::Table => types::Role::Table,
        core::Role::Row => types::Role::Row,
        core::Role::ColumnHeader => types::Role::Columnheader,
        core::Role::RowHeader => types::Role::Rowheader,
        core::Role::Cell => types::Role::Cell,
        core::Role::TabList => types::Role::Tablist,
        core::Role::Tab => types::Role::Tab,
        core::Role::Status => types::Role::Status,
    }
}

fn basis_from_wit(value: types::Basis) -> core::Basis {
    match value {
        types::Basis::Auto => core::Basis::Auto,
        types::Basis::Units(units) => core::Basis::Units(units),
    }
}

fn basis_to_wit(value: core::Basis) -> types::Basis {
    match value {
        core::Basis::Auto => types::Basis::Auto,
        core::Basis::Units(units) => types::Basis::Units(units),
    }
}

fn axis_alignment_from_wit(value: types::AxisAlignment) -> core::AxisAlignment {
    match value {
        types::AxisAlignment::Start => core::AxisAlignment::Start,
        types::AxisAlignment::Center => core::AxisAlignment::Center,
        types::AxisAlignment::End => core::AxisAlignment::End,
        types::AxisAlignment::Stretch => core::AxisAlignment::Stretch,
    }
}

fn axis_alignment_to_wit(value: core::AxisAlignment) -> types::AxisAlignment {
    match value {
        core::AxisAlignment::Start => types::AxisAlignment::Start,
        core::AxisAlignment::Center => types::AxisAlignment::Center,
        core::AxisAlignment::End => types::AxisAlignment::End,
        core::AxisAlignment::Stretch => types::AxisAlignment::Stretch,
    }
}

fn content_alignment_from_wit(value: types::ContentAlignment) -> core::ContentAlignment {
    match value {
        types::ContentAlignment::Start => core::ContentAlignment::Start,
        types::ContentAlignment::Center => core::ContentAlignment::Center,
        types::ContentAlignment::End => core::ContentAlignment::End,
        types::ContentAlignment::SpaceBetween => core::ContentAlignment::SpaceBetween,
        types::ContentAlignment::SpaceAround => core::ContentAlignment::SpaceAround,
        types::ContentAlignment::SpaceEvenly => core::ContentAlignment::SpaceEvenly,
    }
}

fn content_alignment_to_wit(value: core::ContentAlignment) -> types::ContentAlignment {
    match value {
        core::ContentAlignment::Start => types::ContentAlignment::Start,
        core::ContentAlignment::Center => types::ContentAlignment::Center,
        core::ContentAlignment::End => types::ContentAlignment::End,
        core::ContentAlignment::SpaceBetween => types::ContentAlignment::SpaceBetween,
        core::ContentAlignment::SpaceAround => types::ContentAlignment::SpaceAround,
        core::ContentAlignment::SpaceEvenly => types::ContentAlignment::SpaceEvenly,
    }
}

fn overflow_from_wit(value: types::Overflow) -> core::Overflow {
    match value {
        types::Overflow::Visible => core::Overflow::Visible,
        types::Overflow::Clip => core::Overflow::Clip,
        types::Overflow::Scroll => core::Overflow::Scroll,
    }
}

fn overflow_to_wit(value: core::Overflow) -> types::Overflow {
    match value {
        core::Overflow::Visible => types::Overflow::Visible,
        core::Overflow::Clip => types::Overflow::Clip,
        core::Overflow::Scroll => types::Overflow::Scroll,
    }
}

fn key_code_from_wit(value: types::KeyCode) -> core::KeyCode {
    match value {
        types::KeyCode::Char(character) => core::KeyCode::Char(character),
        types::KeyCode::F(number) => core::KeyCode::F(number),
        types::KeyCode::Enter => core::KeyCode::Enter,
        types::KeyCode::Escape => core::KeyCode::Escape,
        types::KeyCode::Tab => core::KeyCode::Tab,
        types::KeyCode::Backspace => core::KeyCode::Backspace,
        types::KeyCode::Delete => core::KeyCode::Delete,
        types::KeyCode::Insert => core::KeyCode::Insert,
        types::KeyCode::Home => core::KeyCode::Home,
        types::KeyCode::End => core::KeyCode::End,
        types::KeyCode::PageUp => core::KeyCode::PageUp,
        types::KeyCode::PageDown => core::KeyCode::PageDown,
        types::KeyCode::Up => core::KeyCode::Up,
        types::KeyCode::Down => core::KeyCode::Down,
        types::KeyCode::Left => core::KeyCode::Left,
        types::KeyCode::Right => core::KeyCode::Right,
        types::KeyCode::Space => core::KeyCode::Space,
    }
}

fn key_code_to_wit(value: core::KeyCode) -> types::KeyCode {
    match value {
        core::KeyCode::Char(character) => types::KeyCode::Char(character),
        core::KeyCode::F(number) => types::KeyCode::F(number),
        core::KeyCode::Enter => types::KeyCode::Enter,
        core::KeyCode::Escape => types::KeyCode::Escape,
        core::KeyCode::Tab => types::KeyCode::Tab,
        core::KeyCode::Backspace => types::KeyCode::Backspace,
        core::KeyCode::Delete => types::KeyCode::Delete,
        core::KeyCode::Insert => types::KeyCode::Insert,
        core::KeyCode::Home => types::KeyCode::Home,
        core::KeyCode::End => types::KeyCode::End,
        core::KeyCode::PageUp => types::KeyCode::PageUp,
        core::KeyCode::PageDown => types::KeyCode::PageDown,
        core::KeyCode::Up => types::KeyCode::Up,
        core::KeyCode::Down => types::KeyCode::Down,
        core::KeyCode::Left => types::KeyCode::Left,
        core::KeyCode::Right => types::KeyCode::Right,
        core::KeyCode::Space => types::KeyCode::Space,
    }
}

fn pointer_transition_from_wit(value: types::PointerTransition) -> core::PointerTransition {
    match value {
        types::PointerTransition::Enter => core::PointerTransition::Enter,
        types::PointerTransition::Leave => core::PointerTransition::Leave,
        types::PointerTransition::Move => core::PointerTransition::Move,
    }
}

fn pointer_transition_to_wit(value: core::PointerTransition) -> types::PointerTransition {
    match value {
        core::PointerTransition::Enter => types::PointerTransition::Enter,
        core::PointerTransition::Leave => types::PointerTransition::Leave,
        core::PointerTransition::Move => types::PointerTransition::Move,
    }
}

fn event_kind_from_wit(value: types::EventKind) -> core::EventKind {
    match value {
        types::EventKind::Activate => core::EventKind::Activate,
        types::EventKind::Change => core::EventKind::Change,
        types::EventKind::Submit => core::EventKind::Submit,
        types::EventKind::Focus => core::EventKind::Focus,
        types::EventKind::Blur => core::EventKind::Blur,
        types::EventKind::Key => core::EventKind::Key,
        types::EventKind::Pointer => core::EventKind::Pointer,
        types::EventKind::Context => core::EventKind::Context,
        types::EventKind::Result => core::EventKind::Result,
    }
}

fn event_kind_to_wit(value: core::EventKind) -> types::EventKind {
    match value {
        core::EventKind::Activate => types::EventKind::Activate,
        core::EventKind::Change => types::EventKind::Change,
        core::EventKind::Submit => types::EventKind::Submit,
        core::EventKind::Focus => types::EventKind::Focus,
        core::EventKind::Blur => types::EventKind::Blur,
        core::EventKind::Key => types::EventKind::Key,
        core::EventKind::Pointer => types::EventKind::Pointer,
        core::EventKind::Context => types::EventKind::Context,
        core::EventKind::Result => types::EventKind::Result,
    }
}

fn scroll_align_from_wit(value: types::ScrollAlign) -> core::ScrollAlign {
    match value {
        types::ScrollAlign::Start => core::ScrollAlign::Start,
        types::ScrollAlign::Center => core::ScrollAlign::Center,
        types::ScrollAlign::End => core::ScrollAlign::End,
        types::ScrollAlign::Nearest => core::ScrollAlign::Nearest,
    }
}

fn scroll_align_to_wit(value: core::ScrollAlign) -> types::ScrollAlign {
    match value {
        core::ScrollAlign::Start => types::ScrollAlign::Start,
        core::ScrollAlign::Center => types::ScrollAlign::Center,
        core::ScrollAlign::End => types::ScrollAlign::End,
        core::ScrollAlign::Nearest => types::ScrollAlign::Nearest,
    }
}

fn error_code_from_wit(value: types::ErrorCode) -> core::ErrorCode {
    match value {
        types::ErrorCode::Denied => core::ErrorCode::Denied,
        types::ErrorCode::NotSupported => core::ErrorCode::NotSupported,
        types::ErrorCode::NotFound => core::ErrorCode::NotFound,
        types::ErrorCode::Invalid => core::ErrorCode::Invalid,
        types::ErrorCode::Timeout => core::ErrorCode::Timeout,
        types::ErrorCode::Cancelled => core::ErrorCode::Cancelled,
        types::ErrorCode::Failed => core::ErrorCode::Failed,
    }
}

fn error_code_to_wit(value: core::ErrorCode) -> types::ErrorCode {
    match value {
        core::ErrorCode::Denied => types::ErrorCode::Denied,
        core::ErrorCode::NotSupported => types::ErrorCode::NotSupported,
        core::ErrorCode::NotFound => types::ErrorCode::NotFound,
        core::ErrorCode::Invalid => types::ErrorCode::Invalid,
        core::ErrorCode::Timeout => types::ErrorCode::Timeout,
        core::ErrorCode::Cancelled => types::ErrorCode::Cancelled,
        core::ErrorCode::Failed => types::ErrorCode::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_core::prelude::*;

    #[test]
    fn context_round_trips() {
        let context = Context::new(Platform::Tui, Size::new(640.0, 384.0));
        let wit = context_to_wit(&context);
        let back = context_from_wit(wit);
        assert_eq!(back, context);
    }

    #[test]
    fn tree_round_trips() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Heading).text("Files"))
            .child(
                Element::new(Kind::Row)
                    .child(Element::new(Kind::Button).text("Refresh"))
                    .child(Element::new(Kind::Spacer)),
            )
            .build();
        let wit = tree_to_wit(&tree);
        let back = tree_from_wit(wit);
        assert_eq!(back, tree);
        assert_eq!(back.validate(), Ok(()));
    }

    #[test]
    fn large_keys_round_trip() {
        let tree = Element::new(Kind::Text)
            .key((1_u64 << 53) + 1)
            .text("hi")
            .build();
        let back = tree_from_wit(tree_to_wit(&tree));
        assert_eq!(back.nodes[0].key, Some((1_u64 << 53) + 1));
    }

    #[test]
    fn event_round_trips() {
        let chord = KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        let event = Event::key(Some(NodeId(1)), chord)
            .with_key(42)
            .with_action(7);
        let wit = event_to_wit(&event);
        let back = event_from_wit(wit);
        assert_eq!(back, event);
    }

    #[test]
    fn effects_round_trip() {
        let effects = Effects::none()
            .with(Effect::call(1, "fs.list", b"[]".to_vec()))
            .with(Effect::dialog(
                2,
                DialogRequest::Confirm {
                    title: "Delete".to_owned(),
                    message: "Are you sure?".to_owned(),
                },
            ))
            .with(Effect::schedule(3, 250));
        let wit = effects_to_wit(&effects);
        let back = Effects::from(effects_from_wit(wit));
        assert_eq!(back, effects);
    }

    #[test]
    fn update_round_trips() {
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Text).text("hi"))
            .build();
        let effects = Effects::none().with(Effect::notify("ready"));
        let update = Update::new(tree, effects);
        let wit = update_to_wit(&update);
        let back = update_from_wit(wit);
        assert_eq!(back, update);
    }

    #[test]
    fn host_features_round_trip() {
        let features = HostFeatures {
            hover: true,
            pointer: false,
            clipboard: true,
            dialogs: false,
            screen_reader: true,
        };
        let wit = host_features_to_wit(features);
        let back = host_features_from_wit(wit);
        assert_eq!(back, features);
    }
}
