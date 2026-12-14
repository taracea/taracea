//! The winit + wry event loop.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};
use wry::{WebView, WebViewBuilder};

use crate::{DesktopError, DesktopOptions};

/// How often the loop drives GTK. WebKit needs the loop even when winit has no
/// window events of its own.
const PUMP: Duration = Duration::from_millis(8);

pub(crate) fn run(options: DesktopOptions) -> Result<(), DesktopError> {
    #[cfg(target_os = "linux")]
    gtk::init().map_err(|error| DesktopError::Window(error.to_string()))?;

    let event_loop = EventLoop::new().map_err(|error| DesktopError::Window(error.to_string()))?;
    let mut shell = Shell {
        options,
        ready: Arc::new(AtomicBool::new(false)),
        window: None,
        webview: None,
        started: Instant::now(),
        error: None,
    };
    event_loop
        .run_app(&mut shell)
        .map_err(|error| DesktopError::Window(error.to_string()))?;
    match shell.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

struct Shell {
    options: DesktopOptions,
    ready: Arc<AtomicBool>,
    window: Option<Window>,
    webview: Option<WebView>,
    started: Instant,
    error: Option<DesktopError>,
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(LogicalSize::new(self.options.width, self.options.height));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => window,
            Err(error) => {
                self.error = Some(DesktopError::Window(error.to_string()));
                event_loop.exit();
                return;
            }
        };

        let mut builder = WebViewBuilder::new().with_url(self.options.url.clone());
        if let Some(deadline) = self.options.smoke {
            let ready = Arc::clone(&self.ready);
            builder = builder
                .with_initialization_script(smoke_probe(deadline))
                .with_ipc_handler(move |request| {
                    if request.body().starts_with("taracea-ready:") {
                        ready.store(true, Ordering::SeqCst);
                    }
                });
        }
        let webview = match builder.build(&window) {
            Ok(webview) => webview,
            Err(error) => {
                self.error = Some(DesktopError::WebView(error.to_string()));
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window);
        self.webview = Some(webview);
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + PUMP));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // WebKit owns a GTK loop of its own. Drive it alongside winit's loop or
        // the page never loads.
        #[cfg(target_os = "linux")]
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }

        if let Some(deadline) = self.options.smoke {
            if self.ready.load(Ordering::SeqCst) {
                event_loop.exit();
                return;
            }
            if self.started.elapsed() > deadline {
                self.error = Some(DesktopError::SmokeTimeout(deadline));
                event_loop.exit();
                return;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + PUMP));
    }
}

/// Polls the renderer and reports the first non-empty frame through the IPC
/// channel. Initialization scripts run before the page, so the probe retries
/// until `window.taracea` exists.
fn smoke_probe(deadline: Duration) -> String {
    let budget = deadline.as_millis().max(1);
    format!(
        "(function () {{
  var until = Date.now() + {budget};
  function poll() {{
    var frame = window.taracea && window.taracea.frame;
    var nodes = frame && frame.nodes;
    if (nodes && nodes.length > 0) {{
      if (window.ipc) window.ipc.postMessage('taracea-ready:' + nodes.length);
      return;
    }}
    if (Date.now() > until) {{
      if (window.ipc) window.ipc.postMessage('taracea-timeout');
      return;
    }}
    setTimeout(poll, 50);
  }}
  setTimeout(poll, 0);
}})();"
    )
}
