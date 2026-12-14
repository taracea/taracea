//! Static server and demo `call` broker shared by the browser and desktop hosts.
//!
//! It serves the static page, the generated `jco` bindings and a demo
//! `/api/call` broker for `fs.list`. Anthracite or another embedder replaces
//! this transport with its own operation endpoint.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use serde::Deserialize;
use serde_json::json;
use taracea_core::prelude::*;
use taracea_host_core::Broker;

use crate::FilesBroker;

const INDEX: &str = include_str!("../web/index.html");
const STYLE: &str = include_str!("../web/style.css");
const APP: &str = include_str!("../web/app.js");
const ENGINE: &str = include_str!("../web/engine.js");
const WORKER: &str = include_str!("../web/worker.js");

/// Handles one renderer command (`/api/command`) and returns a frame JSON value.
pub type CommandHandler =
    Arc<dyn Fn(&str, &serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync>;

/// A bound server, ready to serve in this thread or in the background.
pub struct WebServer {
    listener: TcpListener,
    state: State,
}

struct State {
    broker: Arc<FilesBroker>,
    generated: PathBuf,
    commands: Option<CommandHandler>,
}

impl WebServer {
    /// Binds `address` without serving yet.
    ///
    /// # Errors
    ///
    /// Returns the bind error, for example when the port is taken.
    pub fn bind(address: &str, broker: Arc<FilesBroker>, generated: PathBuf) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        Ok(Self {
            listener,
            state: State {
                broker,
                generated,
                commands: None,
            },
        })
    }

    /// Attaches the renderer command bridge used by the desktop runtime.
    #[must_use]
    pub fn with_commands(mut self, handler: CommandHandler) -> Self {
        self.state.commands = Some(handler);
        self
    }

    /// The bound address. Useful with port `0` in tests and the desktop host.
    ///
    /// # Errors
    ///
    /// Returns the platform lookup error.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// The page URL for the bound address.
    ///
    /// # Errors
    ///
    /// Returns the platform lookup error.
    pub fn url(&self) -> io::Result<String> {
        Ok(format!("http://{}/", self.local_addr()?))
    }

    /// The demo broker, for logging.
    pub fn broker(&self) -> &FilesBroker {
        &self.state.broker
    }

    /// The generated bindings directory, for logging.
    pub fn generated(&self) -> &Path {
        &self.state.generated
    }

    /// Serves until the process exits.
    pub fn serve(self) {
        let state = Arc::new(self.state);
        for stream in self.listener.incoming() {
            match stream {
                Ok(stream) => {
                    let state = Arc::clone(&state);
                    thread::spawn(move || {
                        if let Err(error) = handle(stream, &state) {
                            eprintln!("request failed: {error}");
                        }
                    });
                }
                Err(error) => eprintln!("accept failed: {error}"),
            }
        }
    }

    /// Serves in a detached thread and returns its handle.
    pub fn spawn(self) -> JoinHandle<()> {
        thread::spawn(move || self.serve())
    }
}

#[derive(Deserialize)]
struct CommandBody {
    cmd: String,
    #[serde(default)]
    payload: serde_json::Value,
}

#[derive(Deserialize)]
struct CallBody {
    #[serde(default)]
    request: u32,
    op: String,
    #[serde(default)]
    params: Vec<u8>,
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn handle(mut stream: TcpStream, state: &Arc<State>) -> Result<(), String> {
    let request = read_request(&mut stream).map_err(|error| error.to_string())?;
    let result = route(state, &request);
    let (status, content_type, body) = match result {
        Ok(response) => response,
        Err(error) => (500, "text/plain; charset=utf-8", error.into_bytes()),
    };
    write_response(&mut stream, status, content_type, &body).map_err(|error| error.to_string())
}

fn route(state: &Arc<State>, request: &Request) -> Result<(u16, &'static str, Vec<u8>), String> {
    let path = request.path.split('?').next().unwrap_or("/");
    match (request.method.as_str(), path) {
        ("GET", "/") => Ok((200, "text/html; charset=utf-8", INDEX.as_bytes().to_vec())),
        ("GET", "/app.js") => Ok((
            200,
            "text/javascript; charset=utf-8",
            APP.as_bytes().to_vec(),
        )),
        ("GET", "/engine.js") => Ok((
            200,
            "text/javascript; charset=utf-8",
            ENGINE.as_bytes().to_vec(),
        )),
        ("GET", "/worker.js") => Ok((
            200,
            "text/javascript; charset=utf-8",
            WORKER.as_bytes().to_vec(),
        )),
        ("GET", "/style.css") => Ok((200, "text/css; charset=utf-8", STYLE.as_bytes().to_vec())),
        ("GET", "/health") => Ok((200, "text/plain; charset=utf-8", b"ok".to_vec())),
        ("GET", generated) if generated.starts_with("/generated/") => {
            let Some(file) = generated_path(&state.generated, generated) else {
                return Ok(not_found());
            };
            match std::fs::read(&file) {
                Ok(body) => Ok((200, content_type(&file), body)),
                Err(_) => Ok(not_found()),
            }
        }
        ("POST", "/api/call") => {
            let body: CallBody = serde_json::from_slice(&request.body)
                .map_err(|error| format!("call json: {error}"))?;
            let outcome = state.broker.call(&CallRequest {
                request: body.request,
                op: body.op,
                params: body.params,
            });
            let value = match outcome {
                Outcome::Ok(payload) => json!({
                    "ok": true,
                    "payload": payload,
                    "code": "",
                    "message": "",
                }),
                Outcome::Err { code, message } => json!({
                    "ok": false,
                    "payload": [],
                    "code": code.as_str(),
                    "message": message,
                }),
            };
            Ok((
                200,
                "application/json",
                serde_json::to_vec(&value).map_err(|error| error.to_string())?,
            ))
        }
        ("POST", "/api/command") => {
            let Some(handler) = state.commands.as_ref() else {
                return Ok(not_found());
            };
            let body: CommandBody = serde_json::from_slice(&request.body)
                .map_err(|error| format!("command json: {error}"))?;
            let frame = handler(&body.cmd, &body.payload)?;
            Ok((
                200,
                "application/json",
                serde_json::to_vec(&frame).map_err(|error| error.to_string())?,
            ))
        }
        ("GET", "/api/audit") => {
            let audit = state.broker.audit();
            Ok((
                200,
                "application/json",
                serde_json::to_vec(&audit).map_err(|error| error.to_string())?,
            ))
        }
        _ => Ok(not_found()),
    }
}

fn not_found() -> (u16, &'static str, Vec<u8>) {
    (404, "text/plain; charset=utf-8", b"not found".to_vec())
}

fn generated_path(root: &Path, path: &str) -> Option<PathBuf> {
    let relative = path.strip_prefix("/generated/")?;
    if relative.is_empty() || relative.contains("..") || relative.starts_with('/') {
        return None;
    }
    Some(root.join(relative))
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("js") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("map") => "application/json",
        Some("css") => "text/css; charset=utf-8",
        _ => "application/octet-stream",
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
