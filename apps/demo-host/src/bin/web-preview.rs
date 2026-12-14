//! Test web server for the `FilesApp` WebUI.
//!
//! The app runs natively in this embedder for the first web preview; the browser
//! receives the shared semantic tree and pixel geometry and mirrors it into DOM.
//! The final Phase 4 host runs the same wasm artifact in the browser with `jco`.
//!
//! ```sh
//! cargo run -p taracea-demo-host --bin taracea-files-web -- /path/to/dir
//! ```
//!
//! The server binds `0.0.0.0:5180` by default.

use std::error::Error;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use serde::Deserialize;
use taracea_conformance::FilesApp;
use taracea_core::prelude::*;
use taracea_demo_host::FilesBroker;
use taracea_host_web::WebHost;

const ADDRESS: &str = "0.0.0.0:5180";
const INDEX: &str = include_str!("../../web/index.html");
const STYLE: &str = include_str!("../../web/style.css");
const APP: &str = include_str!("../../web/app.js");

fn main() -> Result<(), Box<dyn Error>> {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".to_owned());
    let session = Arc::new(Mutex::new(Session::new(&root)?));
    let address = std::env::var("TARACEA_WEB_ADDR").unwrap_or_else(|_| ADDRESS.to_owned());
    let listener = TcpListener::bind(&address)?;
    println!("Taracea WebUI on http://{address}");
    println!(
        "broker root: {}",
        session
            .lock()
            .map(|s| s.broker.root().display().to_string())
            .unwrap_or_default()
    );
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let session = Arc::clone(&session);
                thread::spawn(move || {
                    if let Err(error) = handle(stream, &session) {
                        eprintln!("request failed: {error}");
                    }
                });
            }
            Err(error) => eprintln!("accept failed: {error}"),
        }
    }
    Ok(())
}

struct Session {
    host: WebHost,
    app: FilesApp,
    broker: FilesBroker,
}

impl Session {
    fn new(root: &str) -> Result<Self, Box<dyn Error>> {
        let broker = FilesBroker::new(root)?;
        let mut context = Context::new(Platform::Web, Size::new(1280.0, 800.0));
        context.theme = Theme::Dark;
        let mut host = WebHost::new(context.clone())?;
        let mut app = FilesApp::init(&context);
        host.mount_with(&mut app, &broker)?;
        let refresh = KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        for event in host.key(refresh) {
            host.dispatch_with(&mut app, event, &broker)?;
        }
        Ok(Self { host, app, broker })
    }

    fn apply(&mut self, event: ClientEvent) -> Result<(), String> {
        match event {
            ClientEvent::Key {
                code,
                text,
                ctrl,
                alt,
                shift,
                meta,
            } => {
                let chord = chord(
                    &code,
                    text.as_deref(),
                    Modifiers {
                        ctrl,
                        alt,
                        shift,
                        meta,
                    },
                )
                .ok_or_else(|| format!("unknown key: {code}"))?;
                for event in self.host.key(chord) {
                    self.host
                        .dispatch_with(&mut self.app, event, &self.broker)
                        .map_err(|error| error.to_string())?;
                }
            }
            ClientEvent::Click { x, y } => {
                for event in self.host.click(x, y) {
                    self.host
                        .dispatch_with(&mut self.app, event, &self.broker)
                        .map_err(|error| error.to_string())?;
                }
            }
            ClientEvent::Move { x, y } => {
                for event in self.host.pointer(x, y) {
                    self.host
                        .dispatch_with(&mut self.app, event, &self.broker)
                        .map_err(|error| error.to_string())?;
                }
            }
            ClientEvent::Wheel { x, y, lines } => {
                for event in self.host.wheel(x, y, lines) {
                    self.host
                        .dispatch_with(&mut self.app, event, &self.broker)
                        .map_err(|error| error.to_string())?;
                }
            }
            ClientEvent::Resize { width, height } => {
                self.host
                    .set_viewport(Size::new(width, height))
                    .map_err(|error| error.to_string())?;
                self.host
                    .dispatch_with(&mut self.app, Event::context(), &self.broker)
                    .map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientEvent {
    Key {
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
    },
    Click {
        x: f32,
        y: f32,
    },
    Move {
        x: f32,
        y: f32,
    },
    Wheel {
        x: f32,
        y: f32,
        lines: i32,
    },
    Resize {
        width: f32,
        height: f32,
    },
}

fn chord(code: &str, text: Option<&str>, modifiers: Modifiers) -> Option<KeyChord> {
    let code = match code {
        "char" => KeyCode::Char(text?.chars().next()?),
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
        _ => {
            let number = code.strip_prefix('f')?.parse().ok()?;
            KeyCode::F(number)
        }
    };
    Some(KeyChord { code, modifiers })
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn handle(mut stream: TcpStream, session: &Arc<Mutex<Session>>) -> Result<(), String> {
    let request = read_request(&mut stream).map_err(|error| error.to_string())?;
    let result = route(session, &request);
    let (status, content_type, body) = match result {
        Ok(response) => response,
        Err(error) => (500, "text/plain; charset=utf-8", error.into_bytes()),
    };
    write_response(&mut stream, status, content_type, &body).map_err(|error| error.to_string())
}

fn route(
    session: &Arc<Mutex<Session>>,
    request: &Request,
) -> Result<(u16, &'static str, Vec<u8>), String> {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") => Ok((200, "text/html; charset=utf-8", INDEX.as_bytes().to_vec())),
        ("GET", "/app.js") => Ok((
            200,
            "text/javascript; charset=utf-8",
            APP.as_bytes().to_vec(),
        )),
        ("GET", "/style.css") => Ok((200, "text/css; charset=utf-8", STYLE.as_bytes().to_vec())),
        ("GET", "/health") => Ok((200, "text/plain; charset=utf-8", b"ok".to_vec())),
        ("GET", "/api/state") => {
            let session = session.lock().map_err(|_| "session lock poisoned")?;
            let body = serde_json::to_vec(&session.host.state())
                .map_err(|error| format!("state json: {error}"))?;
            Ok((200, "application/json", body))
        }
        ("POST", "/api/event") => {
            let mut value: serde_json::Value = serde_json::from_slice(&request.body)
                .map_err(|error| format!("event json: {error}"))?;
            let revision = value.get("revision").and_then(serde_json::Value::as_u64);
            if let Some(object) = value.as_object_mut() {
                object.remove("revision");
            }
            let event: ClientEvent =
                serde_json::from_value(value).map_err(|error| format!("event json: {error}"))?;
            let mut session = session.lock().map_err(|_| "session lock poisoned")?;
            session.apply(event)?;
            let revision_after = session.host.revision();
            if revision == Some(revision_after) {
                let body = serde_json::json!({
                    "revision": revision_after,
                    "unchanged": true,
                })
                .to_string();
                return Ok((200, "application/json", body.into_bytes()));
            }
            let body = serde_json::to_vec(&session.host.state())
                .map_err(|error| format!("state json: {error}"))?;
            Ok((200, "application/json", body))
        }
        _ => Ok((404, "text/plain; charset=utf-8", b"not found".to_vec())),
    }
}

fn read_request(stream: &mut TcpStream) -> io::Result<Request> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "empty request",
            ));
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(index) = find(&buffer, b"\r\n\r\n") {
            break index + 4;
        }
        if buffer.len() > 1024 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request headers too large",
            ));
        }
    };
    let header = String::from_utf8_lossy(&buffer[..header_end]);
    let mut lines = header.split("\r\n");
    let first = lines.next().unwrap_or_default();
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or("/").to_owned();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = buffer[header_end..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    Ok(Request { method, path, body })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}
