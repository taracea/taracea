//! Web host as a WebAssembly component.
//!
//! The browser owns the app component and passes each `Update` here; this
//! component keeps focus, edit and scroll state, computes the pixel frame and
//! returns the events the app must see. The DOM renderer in JavaScript consumes
//! the frame. The broker is not part of this component: the embedder executes
//! `call` effects and feeds the result back as an `event`.

// Generated canonical-ABI bindings use `unsafe`; the wrapper code itself stays
// in safe Rust. The app ABI crate follows the same rule.
#![allow(missing_docs)] // generated bindings are documented by the WIT file
#![allow(clippy::too_many_arguments)]

use std::cell::RefCell;

use taracea_core::prelude::*;
use taracea_host_web::{MeasuredMetrics, WebHost};

/// Generated host bindings from the canonical WIT.
pub mod bindings {
    wit_bindgen::generate!({
        path: "wit",
        world: "web-host",
        pub_export_macro: true,
        with: {
            "taracea:app/types@1.0.0": generate,
        },
    });
}

pub use bindings::taracea::app::types;

mod convert;

use bindings::exports::taracea::web::host as web;

thread_local! {
    static HOST: RefCell<Option<WebHost>> = const { RefCell::new(None) };
    /// Metrics measured in the browser before `mount`.
    static METRICS: RefCell<Option<MeasuredMetrics>> = const { RefCell::new(None) };
}

struct Component;

impl web::Guest for Component {
    fn set_metrics(input: web::MetricsInput) -> Result<(), String> {
        if !input.cell_width.is_finite()
            || !input.cell_height.is_finite()
            || !input.baseline.is_finite()
            || input.cell_width <= 0.0
            || input.cell_height <= 0.0
            || input.baseline < 0.0
        {
            return Err("invalid text metrics".to_owned());
        }
        let cell = CellMetrics::new(input.cell_width, input.cell_height);
        let mut metrics = MeasuredMetrics::new(cell, input.baseline);
        for (offset, advance) in input.advances.iter().enumerate() {
            let Some(codepoint) = input.first_codepoint.checked_add(offset as u32) else {
                break;
            };
            let Some(ch) = char::from_u32(codepoint) else {
                continue;
            };
            metrics.set_advance(ch, *advance);
        }
        METRICS.with(|slot| *slot.borrow_mut() = Some(metrics.clone()));
        HOST.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut() {
                host.apply_metrics(metrics);
            }
        });
        Ok(())
    }

    fn make_context(
        viewport: types::Size,
        theme: types::Theme,
        color: types::ColorProfile,
    ) -> types::Context {
        let mut context = Context::new(Platform::Web, Size::new(viewport.width, viewport.height));
        context.theme = theme_from_wit(theme);
        context.color = color_from_wit(color);
        context.scale = 1.0;
        context.host_features = HostFeatures::for_platform(Platform::Web);
        context.cell = None;
        context.reduced_motion = false;
        convert::context_to_wit(&context)
    }

    fn mount(update: types::Update, context: types::Context) -> Result<web::Step, String> {
        let context = convert::context_from_wit(context);
        let metrics = METRICS.with(|slot| slot.borrow().clone());
        let mut host = match metrics {
            Some(metrics) => WebHost::with_metrics(context, metrics),
            None => WebHost::new(context),
        }
        .map_err(|error| error.to_string())?;
        host.mount_update(convert::update_from_wit(update))
            .map_err(|error| error.to_string())?;
        let step = settle(&mut host);
        HOST.with(|slot| *slot.borrow_mut() = Some(host));
        Ok(step)
    }

    fn apply(update: types::Update) -> Result<web::Step, String> {
        HOST.with(|slot| {
            let mut slot = slot.borrow_mut();
            let host = slot.as_mut().ok_or("mount before apply")?;
            host.apply_update(convert::update_from_wit(update))
                .map_err(|error| error.to_string())?;
            Ok(settle(host))
        })
    }

    fn key(input: web::KeyInput) -> web::Step {
        with_host(|host| {
            let Some(code) = key_code(&input) else {
                return empty_step(host);
            };
            let chord = KeyChord {
                code,
                modifiers: Modifiers {
                    ctrl: input.ctrl,
                    alt: input.alt,
                    shift: input.shift,
                    meta: input.meta,
                },
            };
            let events = host.key(chord);
            action_step(host, events)
        })
    }

    fn pointer(x: f32, y: f32) -> web::Step {
        with_host(|host| {
            let events = host.pointer(x, y);
            action_step(host, events)
        })
    }

    fn composition_start() -> web::Step {
        with_host(|host| {
            let events = host.composition_start();
            action_step(host, events)
        })
    }

    fn composition_update(text: String) -> web::Step {
        with_host(|host| {
            let events = host.composition_update(&text);
            action_step(host, events)
        })
    }

    fn composition_end(text: String) -> web::Step {
        with_host(|host| {
            let events = host.composition_end(&text);
            action_step(host, events)
        })
    }

    fn paste(text: String) -> web::Step {
        with_host(|host| {
            let events = host.paste(&text);
            action_step(host, events)
        })
    }

    fn cut() -> web::Step {
        with_host(|host| {
            let events = host.cut();
            action_step(host, events)
        })
    }

    fn click(x: f32, y: f32) -> web::Step {
        with_host(|host| {
            let events = host.click(x, y);
            action_step(host, events)
        })
    }

    fn wheel(x: f32, y: f32, lines: i32) -> web::Step {
        with_host(|host| {
            let events = host.wheel(x, y, lines);
            action_step(host, events)
        })
    }

    fn wheel_h(x: f32, y: f32, columns: i32) -> web::Step {
        with_host(|host| {
            let events = host.wheel_h(x, y, columns);
            action_step(host, events)
        })
    }

    fn resize(viewport: types::Size) -> Result<web::Step, String> {
        HOST.with(|slot| {
            let mut slot = slot.borrow_mut();
            let host = slot.as_mut().ok_or("mount before resize")?;
            host.resize(Size::new(viewport.width, viewport.height))
                .map_err(|error| error.to_string())?;
            Ok(settle(host))
        })
    }

    fn current() -> web::Frame {
        with_host(|host| frame(host))
    }

    fn context_event() -> types::Event {
        convert::event_to_wit(&Event::context())
    }

    fn result_event(input: web::ResultInput) -> types::Event {
        let outcome = if input.ok {
            Outcome::Ok(input.payload)
        } else {
            Outcome::Err {
                code: error_code(&input.code),
                message: input.message,
            }
        };
        convert::event_to_wit(&Event::result(input.request, outcome))
    }
}

bindings::export!(Component with_types_in bindings);

fn with_host<T>(f: impl FnOnce(&mut WebHost) -> T) -> T {
    HOST.with(|slot| {
        let mut slot = slot.borrow_mut();
        let host = slot.get_or_insert_with(|| {
            let context = Context::new(Platform::Web, Size::new(1.0, 1.0));
            WebHost::new(context).expect("the default web context is valid")
        });
        f(host)
    })
}

fn settle(host: &mut WebHost) -> web::Step {
    let events = host.take_events();
    step(host, events)
}

fn action_step(host: &mut WebHost, events: Vec<Event>) -> web::Step {
    let mut events = events;
    events.extend(host.take_events());
    step(host, events)
}

fn empty_step(host: &mut WebHost) -> web::Step {
    step(host, Vec::new())
}

fn step(host: &mut WebHost, events: Vec<Event>) -> web::Step {
    web::Step {
        frame: frame(host),
        events: events.iter().map(convert::event_to_wit).collect(),
    }
}

fn frame(host: &WebHost) -> web::Frame {
    let state = host.state();
    let context = host.context();
    web::Frame {
        revision: state.revision as u32,
        theme: convert::theme_to_wit(context.theme),
        color: convert::color_profile_to_wit(context.color),
        viewport: convert::size_to_wit(context.viewport),
        palette: web::Palette {
            surface: state.palette.surface,
            surface_raised: state.palette.surface_raised,
            text: state.palette.text,
            text_muted: state.palette.text_muted,
            accent: state.palette.accent,
            accent_text: state.palette.accent_text,
            danger: state.palette.danger,
            focus: state.palette.focus,
            selection: state.palette.selection,
            disabled: state.palette.disabled,
        },
        focus: state.focus,
        hover: state.hover,
        caret: state.caret.map(|caret| web::Caret {
            node: caret.node,
            x: caret.x,
            y: caret.y,
            height: caret.height as u32,
        }),
        selection: state.selection.map(|selection| web::Selection {
            node: selection.node,
            start: selection.start,
            end: selection.end,
            text: selection.text,
            rects: selection
                .rects
                .into_iter()
                .map(|rect| web::Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width as u32,
                    height: rect.height as u32,
                })
                .collect(),
        }),
        nodes: state
            .nodes
            .into_iter()
            .map(|node| web::Node {
                id: node.id,
                parent: node.parent,
                kind: kind(node.kind),
                role: role(node.role),
                rect: web::Rect {
                    x: node.rect.x,
                    y: node.rect.y,
                    width: node.rect.width as u32,
                    height: node.rect.height as u32,
                },
                label: node.label,
                text: node.text,
                action: node.action,
                focusable: node.focusable,
                disabled: node.disabled,
                selected: node.selected,
                checked: node.checked,
                expanded: node.expanded,
                clips: node.clips,
                style: web::Style {
                    color: node.style.color.to_owned(),
                    background: node.style.background.map(str::to_owned),
                    bold: node.style.bold,
                },
                lines: node
                    .lines
                    .into_iter()
                    .map(|line| web::Line {
                        x: line.x,
                        y: line.y,
                        width: line.width as u32,
                        height: line.height as u32,
                        text: line.text,
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn key_code(input: &web::KeyInput) -> Option<KeyCode> {
    let code = match input.code.as_str() {
        "char" => KeyCode::Char(input.text?),
        "space" => KeyCode::Space,
        "enter" => KeyCode::Enter,
        "escape" => KeyCode::Escape,
        "tab" => KeyCode::Tab,
        "backspace" => KeyCode::Backspace,
        "delete" => KeyCode::Delete,
        "insert" => KeyCode::Insert,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        _ => KeyCode::F(input.code.strip_prefix('f')?.parse().ok()?),
    };
    Some(code)
}

fn theme_from_wit(theme: types::Theme) -> Theme {
    match theme {
        types::Theme::Light => Theme::Light,
        types::Theme::Dark => Theme::Dark,
        types::Theme::Terminal => Theme::Terminal,
    }
}

fn color_from_wit(color: types::ColorProfile) -> ColorProfile {
    match color {
        types::ColorProfile::Mono => ColorProfile::Mono,
        types::ColorProfile::Ansi16 => ColorProfile::Ansi16,
        types::ColorProfile::Ansi256 => ColorProfile::Ansi256,
        types::ColorProfile::Truecolor => ColorProfile::Truecolor,
        types::ColorProfile::Srgb => ColorProfile::Srgb,
    }
}

fn error_code(code: &str) -> ErrorCode {
    match code {
        "denied" => ErrorCode::Denied,
        "not-supported" => ErrorCode::NotSupported,
        "not-found" => ErrorCode::NotFound,
        "timeout" => ErrorCode::Timeout,
        "cancelled" => ErrorCode::Cancelled,
        "failed" => ErrorCode::Failed,
        _ => ErrorCode::Invalid,
    }
}

fn kind(kind: &str) -> types::Kind {
    match kind {
        "row" => types::Kind::Row,
        "column" => types::Kind::Column,
        "spacer" => types::Kind::Spacer,
        "text" => types::Kind::Text,
        "heading" => types::Kind::Heading,
        "button" => types::Kind::Button,
        "textbox" => types::Kind::Textbox,
        "table" => types::Kind::Table,
        "tablist" => types::Kind::Tablist,
        _ => types::Kind::Container,
    }
}

fn role(role: &str) -> types::Role {
    match role {
        "heading" => types::Role::Heading,
        "button" => types::Role::Button,
        "textbox" => types::Role::Textbox,
        "table" => types::Role::Table,
        "row" => types::Role::Row,
        "columnheader" => types::Role::Columnheader,
        "rowheader" => types::Role::Rowheader,
        "cell" => types::Role::Cell,
        "tablist" => types::Role::Tablist,
        "tab" => types::Role::Tab,
        "status" => types::Role::Status,
        _ => types::Role::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bindings::exports::taracea::web::host::Guest;

    #[test]
    fn mounts_and_frames_a_simple_tree() {
        let context = Component::make_context(
            types::Size {
                width: 320.0,
                height: 200.0,
            },
            types::Theme::Dark,
            types::ColorProfile::Srgb,
        );
        let tree = Element::new(Kind::Column)
            .child(Element::new(Kind::Heading).text("Files"))
            .child(Element::new(Kind::Button).text("Refresh").action(1))
            .build();
        let update = convert::update_to_wit(&Update::new(tree, Effects::none()));
        let step = Component::mount(update, context).expect("mount");
        assert_eq!(step.frame.nodes.len(), 3);
        assert_eq!(step.frame.theme, types::Theme::Dark);
        assert_eq!(step.frame.nodes[1].kind, types::Kind::Heading);
        assert_eq!(step.frame.nodes[2].action, Some(1));

        let frame = Component::current();
        assert_eq!(frame.nodes.len(), 3);
        assert_eq!(frame.viewport.width, 320.0);
    }
}
