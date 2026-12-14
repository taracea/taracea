//! A files-browser-shaped app that reaches the file system through `call`.
//!
//! The app owns no platform access. Refresh emits one `fs.list` call with a
//! JSON parameter (`{"path":"."}`); the embedder's broker answers with a JSON
//! result (`{"entries":[{"name","size","dir"}]}`). This is the reference V1
//! encoding convention, not a core requirement.

use serde_json::{Value, json};
use taracea_core::prelude::*;

/// Refresh the listing.
pub const FILES_REFRESH: u32 = 1;
/// Select the local tab.
pub const FILES_TAB_LOCAL: u32 = 2;
/// Select the remote tab.
pub const FILES_TAB_REMOTE: u32 = 3;
/// The filter textbox.
pub const FILES_FILTER: u32 = 4;
/// Go to the parent directory.
pub const FILES_UP: u32 = 5;
/// Open a row; the node key selects the visible entry.
pub const FILES_OPEN: u32 = 6;

/// One entry returned by the broker.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileEntry {
    /// Display name.
    pub name: String,
    /// Size in bytes; zero for a directory.
    pub size: u64,
    /// Whether the entry is a directory.
    pub dir: bool,
}

impl FileEntry {
    /// Creates an entry.
    #[must_use]
    pub fn new(name: impl Into<String>, size: u64, dir: bool) -> Self {
        Self {
            name: name.into(),
            size,
            dir,
        }
    }

    fn size_label(&self) -> String {
        if self.dir {
            "dir".to_owned()
        } else {
            format!("{} B", self.size)
        }
    }
}

/// A files browser that asks the embedder for its listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesApp {
    path: String,
    entries: Vec<FileEntry>,
    filter: String,
    tab: usize,
    request: u32,
    pending: Option<u32>,
    message: String,
}

impl FilesApp {
    /// The current directory parameter sent to the broker.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The last listing returned by the broker.
    #[must_use]
    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    /// The current filter.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// The selected tab.
    #[must_use]
    pub const fn tab(&self) -> usize {
        self.tab
    }

    /// The request in flight, if any.
    #[must_use]
    pub const fn pending(&self) -> Option<u32> {
        self.pending
    }

    /// The status text shown under the table.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    fn visible_entries(&self) -> impl Iterator<Item = (usize, &FileEntry)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.name.contains(&self.filter))
    }

    fn refresh(&mut self) -> Effects {
        self.request = self.request.wrapping_add(1).max(1);
        self.pending = Some(self.request);
        self.message = "Loading…".to_owned();
        let params = json!({ "path": self.path }).to_string().into_bytes();
        Effects::none().with(Effect::call(self.request, "fs.list", params))
    }

    fn open(&mut self, index: usize) -> Effects {
        let Some(entry) = self
            .visible_entries()
            .nth(index)
            .map(|(_, entry)| entry.clone())
        else {
            return Effects::none();
        };
        if entry.dir {
            self.path = join_path(&self.path, &entry.name);
            self.entries.clear();
            self.refresh()
        } else {
            self.message = format!("selected {}", entry.name);
            Effects::none()
        }
    }

    fn up(&mut self) -> Effects {
        let parent = parent_path(&self.path);
        if parent == self.path {
            return Effects::none();
        }
        self.path = parent;
        self.entries.clear();
        self.refresh()
    }

    fn apply_result(&mut self, event: Event) -> Effects {
        if event.request != self.pending {
            return Effects::none();
        }
        self.pending = None;
        match event.payload {
            EventPayload::Result(Outcome::Ok(payload)) => match parse_entries(&payload) {
                Ok(entries) => {
                    self.entries = entries;
                    self.message = count_message(self.entries.len());
                }
                Err(error) => {
                    self.message = format!("invalid listing: {error}");
                }
            },
            EventPayload::Result(Outcome::Err { code, message }) => {
                self.message = format!("{code}: {message}");
            }
            _ => {
                self.message = "unexpected result".to_owned();
            }
        }
        Effects::none()
    }

    fn rows(&self) -> impl Iterator<Item = Element> + '_ {
        self.visible_entries().map(|(index, entry)| {
            let display = if entry.dir {
                format!("{}/", entry.name)
            } else {
                entry.name.clone()
            };
            Element::new(Kind::Row)
                .role(Role::Row)
                .key(index as u64)
                .action(FILES_OPEN)
                .focusable(true)
                .child(
                    Element::new(Kind::Text)
                        .role(Role::Cell)
                        .text(display)
                        .grow(1.0),
                )
                .child(
                    Element::new(Kind::Text)
                        .role(Role::Cell)
                        .text(entry.size_label())
                        .basis(Basis::Units(80.0)),
                )
        })
    }
}

impl App for FilesApp {
    fn init(_context: &Context) -> Self {
        Self {
            path: ".".to_owned(),
            entries: Vec::new(),
            filter: String::new(),
            tab: 0,
            request: 0,
            pending: None,
            message: "Refresh to list".to_owned(),
        }
    }

    fn view(&self, _context: &Context) -> Element {
        let tabs = Element::new(Kind::TabList)
            .label("Scope")
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("Local")
                    .selected(self.tab == 0)
                    .action(FILES_TAB_LOCAL),
            )
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("Remote")
                    .selected(self.tab == 1)
                    .action(FILES_TAB_REMOTE),
            );

        Element::new(Kind::Column)
            .padding(Thickness::uniform(8.0))
            .gap(4.0)
            .child(Element::new(Kind::Heading).text(format!("Files · {}", self.path)))
            .child(
                Element::new(Kind::TextBox)
                    .label("Filter")
                    .value(self.filter.clone())
                    .focusable(true)
                    .action(FILES_FILTER),
            )
            .child(
                Element::new(Kind::Row)
                    .gap(4.0)
                    .child(
                        Element::new(Kind::Button)
                            .text("Refresh")
                            .action(FILES_REFRESH),
                    )
                    .child(Element::new(Kind::Button).text("Up").action(FILES_UP))
                    .child(Element::new(Kind::Spacer)),
            )
            .child(tabs)
            .child(
                Element::new(Kind::Table)
                    .label("Files")
                    .grow(1.0)
                    .min_height(0.0)
                    .children(self.rows()),
            )
            .child(
                Element::new(Kind::Text)
                    .role(Role::Status)
                    .text(self.message.clone()),
            )
    }

    fn update(&mut self, event: Event, _context: &Context) -> Effects {
        match event.kind {
            EventKind::Activate => match event.action {
                Some(FILES_REFRESH) => self.refresh(),
                Some(FILES_UP) => self.up(),
                Some(FILES_OPEN) => {
                    let index = event.key.unwrap_or(u64::MAX);
                    match usize::try_from(index) {
                        Ok(index) => self.open(index),
                        Err(_) => Effects::none(),
                    }
                }
                Some(FILES_TAB_LOCAL) => {
                    self.tab = 0;
                    Effects::none()
                }
                Some(FILES_TAB_REMOTE) => {
                    self.tab = 1;
                    Effects::none()
                }
                _ => Effects::none(),
            },
            EventKind::Change | EventKind::Submit if event.action == Some(FILES_FILTER) => {
                if let EventPayload::Text(text) = event.payload {
                    self.filter = text;
                }
                Effects::none()
            }
            EventKind::Result => self.apply_result(event),
            EventKind::Key => {
                if let EventPayload::Key(chord) = event.payload {
                    if chord.modifiers.ctrl && chord.code == KeyCode::Char('r') {
                        return self.refresh();
                    }
                    if chord.modifiers.is_empty() && chord.code == KeyCode::Backspace {
                        return self.up();
                    }
                }
                Effects::none()
            }
            _ => Effects::none(),
        }
    }
}

fn join_path(path: &str, name: &str) -> String {
    let name = name.trim_matches('/');
    if path == "." || path.is_empty() {
        name.to_owned()
    } else {
        format!("{}/{}", path.trim_end_matches('/'), name)
    }
}

fn parent_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed == "." || trimmed.is_empty() {
        return ".".to_owned();
    }
    match trimmed.rsplit_once('/') {
        Some(("", _)) | Some((".", _)) => ".".to_owned(),
        Some((parent, _)) => parent.to_owned(),
        None => ".".to_owned(),
    }
}

fn count_message(count: usize) -> String {
    if count == 1 {
        "1 entry".to_owned()
    } else {
        format!("{count} entries")
    }
}

fn parse_entries(payload: &[u8]) -> Result<Vec<FileEntry>, String> {
    let value: Value = serde_json::from_slice(payload).map_err(|error| format!("json: {error}"))?;
    let entries = value
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing entries array".to_owned())?;
    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "entry without a name".to_owned())?;
        let size = entry.get("size").and_then(Value::as_u64).unwrap_or(0);
        let dir = entry.get("dir").and_then(Value::as_bool).unwrap_or(false);
        parsed.push(FileEntry::new(name, size, dir));
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    fn refresh_node(app: &FilesApp) -> NodeId {
        let tree = app.view(&context()).build();
        tree.nodes
            .iter()
            .find(|node| node.props.action == Some(FILES_REFRESH))
            .map(|node| node.id)
            .expect("refresh button")
    }

    #[test]
    fn the_initial_view_is_valid_and_empty() {
        let app = FilesApp::init(&context());
        let tree = app.view(&context()).build();
        assert_eq!(tree.validate(), Ok(()));
        assert!(app.entries().is_empty());
        assert!(tree.nodes.iter().any(|node| {
            node.role == Role::Status && node.props.text.as_deref() == Some("Refresh to list")
        }));
    }

    #[test]
    fn refresh_emits_one_fs_list_call() {
        let context = context();
        let mut app = FilesApp::init(&context);
        let node = refresh_node(&app);
        let effects = app.update(Event::activate(node).with_action(FILES_REFRESH), &context);
        assert_eq!(effects.len(), 1);
        let Effect::Call(call) = &effects.as_slice()[0] else {
            panic!("expected a call");
        };
        assert_eq!(call.op, "fs.list");
        let params: Value = serde_json::from_slice(&call.params).unwrap();
        assert_eq!(params["path"], ".");
        assert_eq!(app.pending(), Some(call.request));
    }

    #[test]
    fn a_ok_result_populates_the_table() {
        let context = context();
        let mut app = FilesApp::init(&context);
        let node = refresh_node(&app);
        let effects = app.update(Event::activate(node).with_action(FILES_REFRESH), &context);
        let Effect::Call(call) = &effects.as_slice()[0] else {
            panic!("expected a call");
        };
        let payload = json!({
            "entries": [
                { "name": "alpha.txt", "size": 5, "dir": false },
                { "name": "logs", "size": 0, "dir": true }
            ]
        })
        .to_string()
        .into_bytes();
        app.update(Event::result(call.request, Outcome::Ok(payload)), &context);
        assert_eq!(app.entries().len(), 2);
        assert_eq!(app.entries()[0], FileEntry::new("alpha.txt", 5, false));
        assert_eq!(app.message(), "2 entries");
        let tree = app.view(&context).build();
        assert!(
            tree.nodes
                .iter()
                .any(|node| { node.props.text.as_deref() == Some("alpha.txt") })
        );
    }

    #[test]
    fn an_error_result_is_visible_and_clears_pending() {
        let context = context();
        let mut app = FilesApp::init(&context);
        let node = refresh_node(&app);
        let effects = app.update(Event::activate(node).with_action(FILES_REFRESH), &context);
        let Effect::Call(call) = &effects.as_slice()[0] else {
            panic!("expected a call");
        };
        app.update(
            Event::result(
                call.request,
                Outcome::error(ErrorCode::Denied, "outside the root"),
            ),
            &context,
        );
        assert_eq!(app.pending(), None);
        assert!(app.message().contains("denied"));
        assert!(app.entries().is_empty());
    }

    #[test]
    fn results_for_an_unknown_request_are_ignored() {
        let context = context();
        let mut app = FilesApp::init(&context);
        let before = app.clone();
        app.update(
            Event::result(99, Outcome::Ok(b"{\"entries\":[]}".to_vec())),
            &context,
        );
        assert_eq!(app, before);
        assert_eq!(app.pending(), None);
    }

    #[test]
    fn the_filter_is_local_and_does_not_call_the_broker() {
        let context = context();
        let mut app = FilesApp::init(&context);
        app.entries = vec![
            FileEntry::new("alpha.txt", 5, false),
            FileEntry::new("beta.log", 3, false),
        ];
        let effects = app.update(
            Event::change(NodeId(2), "bet").with_action(FILES_FILTER),
            &context,
        );
        assert!(effects.is_empty());
        assert_eq!(app.filter(), "bet");
        let tree = app.view(&context).build();
        assert!(
            tree.nodes
                .iter()
                .any(|node| { node.props.text.as_deref() == Some("beta.log") })
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|node| { node.props.text.as_deref() == Some("alpha.txt") })
        );
    }

    #[test]
    fn opening_a_directory_changes_the_path_and_lists_it() {
        let context = context();
        let mut app = FilesApp::init(&context);
        app.entries = vec![
            FileEntry::new("logs", 0, true),
            FileEntry::new("alpha.txt", 5, false),
        ];

        let effects = app.update(
            Event::activate(NodeId(10))
                .with_action(FILES_OPEN)
                .with_key(0),
            &context,
        );
        assert_eq!(app.path(), "logs");
        assert!(app.entries().is_empty());
        let Effect::Call(call) = &effects.as_slice()[0] else {
            panic!("expected a call");
        };
        let params: Value = serde_json::from_slice(&call.params).unwrap();
        assert_eq!(params["path"], "logs");

        let payload = json!({
            "entries": [{ "name": "inner.txt", "size": 2, "dir": false }]
        })
        .to_string()
        .into_bytes();
        app.update(Event::result(call.request, Outcome::Ok(payload)), &context);
        assert_eq!(app.entries(), &[FileEntry::new("inner.txt", 2, false)]);
        let tree = app.view(&context).build();
        assert!(
            tree.nodes
                .iter()
                .any(|node| { node.props.text.as_deref() == Some("Files · logs") })
        );

        let effects = app.update(Event::activate(NodeId(5)).with_action(FILES_UP), &context);
        assert_eq!(app.path(), ".");
        assert!(matches!(
            &effects.as_slice()[0],
            Effect::Call(call) if call.op == "fs.list"
        ));
    }

    #[test]
    fn opening_a_file_selects_it_without_a_call() {
        let context = context();
        let mut app = FilesApp::init(&context);
        app.entries = vec![FileEntry::new("alpha.txt", 5, false)];
        let effects = app.update(
            Event::activate(NodeId(10))
                .with_action(FILES_OPEN)
                .with_key(0),
            &context,
        );
        assert!(effects.is_empty());
        assert_eq!(app.path(), ".");
        assert_eq!(app.message(), "selected alpha.txt");
    }

    #[test]
    fn path_helpers_stay_inside_the_root() {
        assert_eq!(join_path(".", "logs"), "logs");
        assert_eq!(join_path("logs", "2026"), "logs/2026");
        assert_eq!(parent_path("."), ".");
        assert_eq!(parent_path("logs"), ".");
        assert_eq!(parent_path("logs/2026"), "logs");
        assert_eq!(parent_path("/"), ".");
    }
}
