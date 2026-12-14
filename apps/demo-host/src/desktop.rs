//! The desktop sandboxed runtime.
//!
//! In sandboxed mode the desktop host runs the app component itself with
//! wasmtime (`taracea-wasm`), drives the shared `taracea-host-web` state and
//! routes `call` effects to the embedder broker. The page in the WebView is
//! only the renderer: it posts commands to `/api/command` and draws the frame
//! the host returns. This is the same app artifact and the same renderer as the
//! browser host; the host component that runs in the browser page is replaced
//! by the native `WebHost`.

use std::collections::VecDeque;
use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use taracea_core::prelude::*;
use taracea_host_core::Broker;
use taracea_host_web::{CELL, MeasuredMetrics, WebError, WebHost};
use taracea_wasm::{WasmError, WasmHost};

use crate::FilesBroker;

const BUDGET: usize = 64;

/// Why a desktop engine command failed.
#[derive(Debug)]
pub enum EngineError {
    /// The app guest failed.
    Wasm(WasmError),
    /// The host rejected the update or geometry.
    Web(WebError),
    /// The command payload was malformed.
    Json(String),
    /// A command arrived before `start`.
    NotStarted,
    /// Effects kept producing events past the budget.
    EffectLoop,
    /// The command name is unknown.
    UnknownCommand(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wasm(error) => write!(f, "{error}"),
            Self::Web(error) => write!(f, "{error}"),
            Self::Json(message) => write!(f, "command json: {message}"),
            Self::NotStarted => f.write_str("command before start"),
            Self::EffectLoop => f.write_str("effects kept producing events"),
            Self::UnknownCommand(name) => write!(f, "unknown command: {name}"),
        }
    }
}

impl Error for EngineError {}

impl From<WasmError> for EngineError {
    fn from(error: WasmError) -> Self {
        Self::Wasm(error)
    }
}

impl From<WebError> for EngineError {
    fn from(error: WebError) -> Self {
        Self::Web(error)
    }
}

/// One sandboxed files app and its web host state.
pub struct DesktopEngine {
    app: WasmHost,
    broker: Arc<FilesBroker>,
    context: Context,
    host: Option<WebHost>,
}

impl DesktopEngine {
    /// Loads the app component (the same artifact the browser uses).
    ///
    /// # Errors
    ///
    /// Returns a wasm error when the component cannot be loaded or does not
    /// implement `taracea:app`.
    pub fn new(app_path: impl AsRef<Path>, broker: Arc<FilesBroker>) -> Result<Self, EngineError> {
        let app = WasmHost::from_file(app_path)?;
        Ok(Self {
            app,
            broker,
            context: Context::new(Platform::Web, Size::new(800.0, 600.0)),
            host: None,
        })
    }

    /// Runs one renderer command and returns the resulting frame JSON.
    ///
    /// # Errors
    ///
    /// Returns a command, wasm, host or effect-loop error.
    pub fn command(&mut self, name: &str, payload: &Value) -> Result<Value, EngineError> {
        match name {
            "start" => self.start(payload),
            "refresh" => self.key(ctrl_r()),
            "key" => {
                let input: KeyInput = parse(payload)?;
                self.key(input.chord())
            }
            "pointer" => {
                let input: Point = parse(payload)?;
                let events = self.host()?.pointer(input.x, input.y);
                self.dispatch(events)
            }
            "click" => {
                let input: Point = parse(payload)?;
                let events = self.host()?.click(input.x, input.y);
                self.dispatch(events)
            }
            "wheel" => {
                let input: Wheel = parse(payload)?;
                let events = self.host()?.wheel(input.x, input.y, input.lines);
                self.dispatch(events)
            }
            "wheel-h" => {
                let input: WheelH = parse(payload)?;
                let events = self.host()?.wheel_h(input.x, input.y, input.columns);
                self.dispatch(events)
            }
            "resize" => {
                let input: ResizePayload = parse(payload)?;
                self.resize(input.viewport.size())?;
                self.frame()
            }
            "metrics" => {
                let input: MetricsPayload = parse(payload)?;
                {
                    let host = self.host()?;
                    if let Some(metrics) = input.metrics {
                        host.apply_metrics(metrics.parse());
                    }
                    host.resize(input.viewport.size())?;
                }
                self.dispatch(Vec::new())
            }
            "cut" => {
                let events = self.host()?.cut();
                self.dispatch(events)
            }
            "paste" => {
                let text: String = parse(payload)?;
                let events = self.host()?.paste(&text);
                self.dispatch(events)
            }
            "composition-start" => {
                let events = self.host()?.composition_start();
                self.dispatch(events)
            }
            "composition-update" => {
                let text: String = parse(payload)?;
                let events = self.host()?.composition_update(&text);
                self.dispatch(events)
            }
            "composition-end" => {
                let text: String = parse(payload)?;
                let events = self.host()?.composition_end(&text);
                self.dispatch(events)
            }
            "cancel-pending" => self.frame(),
            other => Err(EngineError::UnknownCommand(other.to_owned())),
        }
    }

    fn start(&mut self, payload: &Value) -> Result<Value, EngineError> {
        let input: StartInput = parse(payload)?;
        let viewport = input.viewport.size();
        let mut context = Context::new(Platform::Web, viewport);
        context.theme = parse_theme(&input.theme);
        context.color = parse_color(&input.color);
        self.context = context;
        let update = self.app.init(&self.context)?;
        let host = match input.metrics {
            Some(metrics) => WebHost::with_metrics(self.context.clone(), metrics.parse())?,
            None => WebHost::new(self.context.clone())?,
        };
        self.host = Some(host);
        self.host()?.mount_update(update)?;
        self.process(Vec::new())?;
        self.frame()
    }

    fn resize(&mut self, viewport: Size) -> Result<(), EngineError> {
        {
            let host = self.host()?;
            host.resize(viewport)?;
        }
        self.context = self.host()?.context().clone();
        self.process(Vec::new())?;
        let update = self.app.dispatch(&self.context, &Event::context())?;
        let mut queue = VecDeque::new();
        self.apply(update, &mut queue)?;
        self.process(queue.into_iter().collect())
    }

    fn key(&mut self, chord: KeyChord) -> Result<Value, EngineError> {
        let events = self.host()?.key(chord);
        self.dispatch(events)
    }

    fn dispatch(&mut self, events: Vec<Event>) -> Result<Value, EngineError> {
        self.process(events)?;
        self.frame()
    }

    fn process(&mut self, events: Vec<Event>) -> Result<(), EngineError> {
        let mut queue: VecDeque<Event> = self.host()?.take_events().into();
        queue.extend(events);
        let mut budget = BUDGET;
        while let Some(event) = queue.pop_front() {
            if budget == 0 {
                return Err(EngineError::EffectLoop);
            }
            budget -= 1;
            let update = {
                let context = self.host()?.context().clone();
                self.app.dispatch(&context, &event)?
            };
            self.apply(update, &mut queue)?;
        }
        Ok(())
    }

    fn apply(&mut self, update: Update, queue: &mut VecDeque<Event>) -> Result<(), EngineError> {
        let calls = calls_of(&update.effects);
        {
            let host = self.host()?;
            host.apply_update(update)?;
            queue.extend(host.take_events());
        }
        for request in calls {
            let outcome = self.broker.call(&request);
            queue.push_back(Event::result(request.request, outcome));
        }
        Ok(())
    }

    fn frame(&self) -> Result<Value, EngineError> {
        let host = self.host.as_ref().ok_or(EngineError::NotStarted)?;
        serde_json::to_value(host.state()).map_err(|error| EngineError::Json(error.to_string()))
    }

    fn host(&mut self) -> Result<&mut WebHost, EngineError> {
        self.host.as_mut().ok_or(EngineError::NotStarted)
    }
}

fn calls_of(effects: &Effects) -> Vec<CallRequest> {
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Call(request) => Some(request.clone()),
            _ => None,
        })
        .collect()
}

fn ctrl_r() -> KeyChord {
    KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    })
}

fn parse<T: for<'de> Deserialize<'de>>(value: &Value) -> Result<T, EngineError> {
    serde_json::from_value(value.clone()).map_err(|error| EngineError::Json(error.to_string()))
}

fn parse_theme(name: &str) -> Theme {
    match name {
        "light" => Theme::Light,
        "terminal" => Theme::Terminal,
        _ => Theme::Dark,
    }
}

fn parse_color(name: &str) -> ColorProfile {
    match name {
        "mono" => ColorProfile::Mono,
        "ansi16" => ColorProfile::Ansi16,
        "ansi256" => ColorProfile::Ansi256,
        "truecolor" => ColorProfile::Truecolor,
        _ => ColorProfile::Srgb,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartInput {
    viewport: ViewportInput,
    theme: String,
    color: String,
    metrics: Option<MetricsInput>,
}

#[derive(Deserialize)]
struct ResizePayload {
    viewport: ViewportInput,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewportInput {
    width: f32,
    height: f32,
}

impl ViewportInput {
    fn size(&self) -> Size {
        Size::new(self.width.max(1.0), self.height.max(1.0))
    }
}

#[derive(Deserialize)]
struct MetricsPayload {
    viewport: ViewportInput,
    metrics: Option<MetricsInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MetricsInput {
    cell_width: f32,
    cell_height: f32,
    baseline: f32,
    first_codepoint: u32,
    advances: Vec<f32>,
}

impl MetricsInput {
    fn parse(&self) -> MeasuredMetrics {
        if !self.cell_width.is_finite()
            || !self.cell_height.is_finite()
            || !self.baseline.is_finite()
            || self.cell_width <= 0.0
            || self.cell_height <= 0.0
            || self.baseline < 0.0
        {
            return MeasuredMetrics::monospace(CELL);
        }
        let mut metrics = MeasuredMetrics::new(
            CellMetrics::new(self.cell_width, self.cell_height),
            self.baseline,
        );
        for (offset, advance) in self.advances.iter().enumerate() {
            let Some(code) = self.first_codepoint.checked_add(offset as u32) else {
                break;
            };
            if let Some(ch) = char::from_u32(code) {
                metrics.set_advance(ch, *advance);
            }
        }
        metrics
    }
}

#[derive(Deserialize)]
struct Point {
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
struct Wheel {
    x: f32,
    y: f32,
    lines: i32,
}

#[derive(Deserialize)]
struct WheelH {
    x: f32,
    y: f32,
    columns: i32,
}

#[derive(Deserialize)]
struct KeyInput {
    code: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    ctrl: bool,
    #[serde(default)]
    alt: bool,
    #[serde(default)]
    shift: bool,
    #[serde(default)]
    meta: bool,
}

impl KeyInput {
    fn chord(&self) -> KeyChord {
        let code = match self.code.as_str() {
            "tab" => KeyCode::Tab,
            "enter" => KeyCode::Enter,
            "space" => KeyCode::Space,
            "escape" => KeyCode::Escape,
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
            _ => self
                .text
                .as_deref()
                .and_then(|text| text.chars().next())
                .map_or(KeyCode::Escape, KeyCode::Char),
        };
        KeyChord::new(code).with_modifiers(Modifiers {
            ctrl: self.ctrl,
            alt: self.alt,
            shift: self.shift,
            meta: self.meta,
        })
    }
}
