//! Native GTK shell: menus, dialogs and drag and drop around the web renderer.
//!
//! `winit` does not expose the GTK container that `wry` creates for the
//! WebView, so on Linux the window is a `gtk::Window` with its own box: a
//! native menu bar on top and the web view filling the rest.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix};

use super::smoke_probe;
use crate::{DesktopError, DesktopOptions, OpenRoot};

pub(crate) fn run(options: DesktopOptions) -> Result<(), DesktopError> {
    gtk::init().map_err(|error| DesktopError::Window(error.to_string()))?;

    let DesktopOptions {
        title,
        url,
        width,
        height,
        smoke,
        on_open,
        open_requests,
    } = options;

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(&title);
    window.set_default_size(width as i32, height as i32);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&root);

    let shell = Rc::new(Shell {
        window: window.clone(),
        url,
        on_open,
        webview: RefCell::new(None),
        error: RefCell::new(None),
    });

    let menu = build_menu(&shell);
    root.pack_start(&menu, false, false, 0);

    let ready = Rc::new(Cell::new(false));
    let mut builder = WebViewBuilder::new().with_url(shell.url.clone());
    if let Some(deadline) = smoke {
        let ready_ipc = Rc::clone(&ready);
        builder = builder
            .with_initialization_script(smoke_probe(deadline))
            .with_ipc_handler(move |request| {
                if request.body().starts_with("taracea-ready:") {
                    ready_ipc.set(true);
                }
            });
    }
    let webview = builder
        .build_gtk(&root)
        .map_err(|error| DesktopError::WebView(error.to_string()))?;
    *shell.webview.borrow_mut() = Some(webview);

    window.show_all();
    install_drop(&window, Rc::clone(&shell));
    window.connect_destroy(|_| gtk::main_quit());

    if let Some(deadline) = smoke {
        let shell_timer = Rc::clone(&shell);
        let started = Instant::now();
        gtk::glib::timeout_add_local(Duration::from_millis(50), move || {
            if ready.get() {
                gtk::main_quit();
                return gtk::glib::ControlFlow::Break;
            }
            if started.elapsed() > deadline {
                *shell_timer.error.borrow_mut() = Some(DesktopError::SmokeTimeout(deadline));
                gtk::main_quit();
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    if let Some(requests) = open_requests {
        let shell_chan = Rc::clone(&shell);
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            while let Ok(path) = requests.try_recv() {
                shell_chan.open(&path);
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    gtk::main();
    match shell.error.borrow_mut().take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

struct Shell {
    window: gtk::Window,
    url: String,
    on_open: Option<OpenRoot>,
    webview: RefCell<Option<WebView>>,
    error: RefCell<Option<DesktopError>>,
}

impl Shell {
    fn open(&self, path: &Path) {
        if let Some(open) = self.on_open.as_ref() {
            open(path);
        }
        self.reload();
    }

    fn reload(&self) {
        if let Some(webview) = self.webview.borrow().as_ref() {
            let _ = webview.reload();
        }
    }

    fn about(&self) {
        let dialog = gtk::MessageDialog::new(
            Some(&self.window),
            gtk::DialogFlags::MODAL,
            gtk::MessageType::Info,
            gtk::ButtonsType::Ok,
            "Taracea Files\n\nA Taracea desktop host: native shell, shared web renderer.",
        );
        let _ = dialog.run();
        dialog.close();
    }
}

fn build_menu(shell: &Rc<Shell>) -> gtk::MenuBar {
    let bar = gtk::MenuBar::new();

    let file = gtk::MenuItem::with_label("File");
    let file_menu = gtk::Menu::new();

    let open = gtk::MenuItem::with_label("Open Folder…");
    let open_shell = Rc::clone(shell);
    open.connect_activate(move |_| open_folder(&open_shell));
    file_menu.append(&open);

    let reload = gtk::MenuItem::with_label("Reload");
    let reload_shell = Rc::clone(shell);
    reload.connect_activate(move |_| reload_shell.reload());
    file_menu.append(&reload);

    let quit = gtk::MenuItem::with_label("Quit");
    quit.connect_activate(|_| gtk::main_quit());
    file_menu.append(&quit);

    file.set_submenu(Some(&file_menu));
    bar.append(&file);

    let help = gtk::MenuItem::with_label("Help");
    let help_menu = gtk::Menu::new();
    let about = gtk::MenuItem::with_label("About");
    let about_shell = Rc::clone(shell);
    about.connect_activate(move |_| about_shell.about());
    help_menu.append(&about);
    help.set_submenu(Some(&help_menu));
    bar.append(&help);

    bar
}

fn open_folder(shell: &Rc<Shell>) {
    let dialog = gtk::FileChooserDialog::with_buttons(
        Some("Open Folder"),
        Some(&shell.window),
        gtk::FileChooserAction::SelectFolder,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Open", gtk::ResponseType::Accept),
        ],
    );
    dialog.set_modal(true);
    if dialog.run() == gtk::ResponseType::Accept
        && let Some(path) = dialog.filename()
    {
        shell.open(&path);
    }
    dialog.close();
}

fn install_drop(window: &gtk::Window, shell: Rc<Shell>) {
    let targets = [gtk::TargetEntry::new(
        "text/uri-list",
        gtk::TargetFlags::empty(),
        0,
    )];
    window.drag_dest_set(gtk::DestDefaults::ALL, &targets, gtk::gdk::DragAction::COPY);
    window.connect_drag_data_received(move |_, _, _, _, data, _, _| {
        let Some(uri) = data.uris().first().cloned() else {
            return;
        };
        let Some(path) = gtk::gio::File::for_uri(uri.as_str()).path() else {
            return;
        };
        if path.is_dir() {
            shell.open(&path);
        }
    });
}
