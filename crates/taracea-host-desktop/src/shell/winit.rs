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

use super::smoke_probe;
use crate::{DesktopError, DesktopOptions};

/// How often the loop polls the open channel while the window is alive.
const PUMP: Duration = Duration::from_millis(8);

pub(crate) fn run(options: DesktopOptions) -> Result<(), DesktopError> {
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
        if let Some(requests) = self.options.open_requests.as_ref() {
            while let Ok(path) = requests.try_recv() {
                if let Some(open) = self.options.on_open.as_ref() {
                    open(&path);
                }
                if let Some(webview) = self.webview.as_ref() {
                    let _ = webview.reload();
                }
            }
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
