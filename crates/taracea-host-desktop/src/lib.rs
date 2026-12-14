//! The desktop host.
//!
//! V1 is a native shell around the web renderer, not a new renderer: `winit`
//! owns the window and `wry` hosts a WebView that loads the same page the
//! browser host serves. The app, the frame contract and the shared geometry are
//! unchanged; the embedder only supplies the URL, the assets and the `call`
//! transport.
//!
//! The `desktop` feature pulls in the window stack. Without it the crate still
//! compiles (CI's portable jobs do not have GTK/WebKit) and [`run`] returns
//! [`DesktopError::Unsupported`].
//!
//! ```sh
//! cargo run -p taracea-demo-host --bin taracea-files-desktop --features desktop -- /path/to/dir
//! ```
//!
//! Platform notes live in `docs/design/hosts.md`; on musl the binary needs
//! dynamic linking (`-C target-feature=-crt-static`) and the GTK loop must be
//! driven alongside winit's (`gtk::main_iteration_do`) or WebKit never loads.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]

use std::error::Error;
use std::fmt;
use std::time::Duration;

/// Options for one desktop window.
#[derive(Clone, Debug)]
pub struct DesktopOptions {
    /// Window title.
    pub title: String,
    /// Page to load, normally a loopback URL served by the embedder.
    pub url: String,
    /// Initial inner width in logical pixels.
    pub width: u32,
    /// Initial inner height in logical pixels.
    pub height: u32,
    /// When set, boot the page, wait for a non-empty frame and exit.
    ///
    /// This is the headless smoke mode: it turns the shell into a test that
    /// proves the window, WebKit and the renderer work together.
    pub smoke: Option<Duration>,
}

impl Default for DesktopOptions {
    fn default() -> Self {
        Self {
            title: "Taracea".to_owned(),
            url: "about:blank".to_owned(),
            width: 1024,
            height: 720,
            smoke: None,
        }
    }
}

/// Why the desktop shell could not start or finish.
#[derive(Debug)]
pub enum DesktopError {
    /// The crate was built without the `desktop` feature.
    Unsupported,
    /// The window system rejected the window or event loop.
    Window(String),
    /// The WebView could not be created or loaded.
    WebView(String),
    /// Smoke mode did not see a rendered frame before the deadline.
    SmokeTimeout(Duration),
}

impl fmt::Display for DesktopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => {
                f.write_str("taracea-host-desktop was built without the `desktop` feature")
            }
            Self::Window(message) => write!(f, "desktop window: {message}"),
            Self::WebView(message) => write!(f, "desktop webview: {message}"),
            Self::SmokeTimeout(after) => {
                write!(f, "desktop smoke: no frame after {after:?}")
            }
        }
    }
}

impl Error for DesktopError {}

/// Runs one desktop window until it closes (or until smoke mode finishes).
///
/// This blocks the calling thread on the platform event loop.
///
/// # Errors
///
/// Returns [`DesktopError::Unsupported`] without the feature, or a window,
/// WebView or smoke failure.
pub fn run(options: DesktopOptions) -> Result<(), DesktopError> {
    #[cfg(feature = "desktop")]
    {
        shell::run(options)
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = options;
        Err(DesktopError::Unsupported)
    }
}

#[cfg(feature = "desktop")]
mod shell;
