//! A deterministic demo app used by the conformance kit.
//!
//! It exercises the V1 primitives without touching a platform: a heading, a
//! filter textbox, a toolbar, a tablist, a table of rows and a status line.

use taracea_core::prelude::*;

/// Refresh the listing.
pub const ACTION_REFRESH: u32 = 1;
/// Select the local tab.
pub const ACTION_TAB_LOCAL: u32 = 2;
/// Select the remote tab.
pub const ACTION_TAB_REMOTE: u32 = 3;
/// The filter textbox.
pub const ACTION_FILTER: u32 = 4;

/// A deterministic files-browser-shaped app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemoApp {
    items: Vec<String>,
    filter: String,
    tab: usize,
    refreshes: u32,
}

impl DemoApp {
    /// Items visible under the current filter.
    #[must_use]
    pub fn visible_items(&self) -> Vec<(usize, &str)> {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.contains(&self.filter))
            .map(|(index, item)| (index, item.as_str()))
            .collect()
    }

    /// The selected tab.
    #[must_use]
    pub const fn tab(&self) -> usize {
        self.tab
    }

    /// The current filter.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    fn refresh(&mut self) -> Effects {
        self.refreshes += 1;
        self.items.push(format!("item-{}", self.refreshes));
        Effects::none().with(Effect::notify("refreshed"))
    }
}

impl App for DemoApp {
    fn init(_context: &Context) -> Self {
        Self {
            items: vec!["alpha".to_owned(), "beta".to_owned(), "gamma".to_owned()],
            filter: String::new(),
            tab: 0,
            refreshes: 0,
        }
    }

    fn view(&self, _context: &Context) -> Element {
        let rows = self.visible_items().into_iter().map(|(index, item)| {
            Element::new(Kind::Row)
                .role(Role::Row)
                .key(index as u64)
                .child(
                    Element::new(Kind::Text)
                        .role(Role::Cell)
                        .text(item.to_owned())
                        .grow(1.0),
                )
                .child(
                    Element::new(Kind::Text)
                        .role(Role::Cell)
                        .text(format!("{} B", item.len()))
                        .basis(Basis::Units(80.0)),
                )
        });

        let tabs = Element::new(Kind::TabList)
            .label("Scope")
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("Local")
                    .selected(self.tab == 0)
                    .action(ACTION_TAB_LOCAL),
            )
            .child(
                Element::new(Kind::Button)
                    .role(Role::Tab)
                    .text("Remote")
                    .selected(self.tab == 1)
                    .action(ACTION_TAB_REMOTE),
            );

        Element::new(Kind::Column)
            .padding(Thickness::uniform(8.0))
            .gap(4.0)
            .child(Element::new(Kind::Heading).text("Files"))
            .child(
                Element::new(Kind::TextBox)
                    .label("Filter")
                    .value(self.filter.clone())
                    .action(ACTION_FILTER),
            )
            .child(
                Element::new(Kind::Row)
                    .gap(4.0)
                    .child(
                        Element::new(Kind::Button)
                            .text("Refresh")
                            .action(ACTION_REFRESH),
                    )
                    .child(Element::new(Kind::Spacer)),
            )
            .child(tabs)
            .child(Element::new(Kind::Table).label("Files").children(rows))
            .child(
                Element::new(Kind::Text)
                    .role(Role::Status)
                    .text(format!("{} items", self.visible_items().len())),
            )
    }

    fn update(&mut self, event: Event, _context: &Context) -> Effects {
        match event.kind {
            EventKind::Activate => match event.action {
                Some(ACTION_REFRESH) => self.refresh(),
                Some(ACTION_TAB_LOCAL) => {
                    self.tab = 0;
                    Effects::none()
                }
                Some(ACTION_TAB_REMOTE) => {
                    self.tab = 1;
                    Effects::none()
                }
                _ => Effects::none(),
            },
            EventKind::Change | EventKind::Submit if event.action == Some(ACTION_FILTER) => {
                if let EventPayload::Text(text) = event.payload {
                    self.filter = text;
                }
                Effects::none()
            }
            EventKind::Key => {
                if let EventPayload::Key(chord) = event.payload
                    && chord.modifiers.ctrl
                    && chord.code == KeyCode::Char('r')
                {
                    return self.refresh();
                }
                Effects::none()
            }
            _ => Effects::none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taracea_core::validate::validate_tree;

    fn context() -> Context {
        Context::new(Platform::Headless, Size::new(800.0, 600.0))
    }

    #[test]
    fn the_initial_view_is_valid() {
        let app = DemoApp::init(&context());
        let tree = app.view(&context()).build();
        assert_eq!(validate_tree(&tree, &Limits::default()), Ok(()));
        assert_eq!(tree.len(), 20);
    }

    #[test]
    fn refresh_adds_an_item_and_notifies() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let effects = app.refresh();
        assert_eq!(app.items.len(), 4);
        assert_eq!(effects.len(), 1);
        assert!(matches!(effects.as_slice()[0], Effect::Notify(_)));
    }

    #[test]
    fn the_filter_updates_the_visible_rows() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let event = Event::change(NodeId(2), "bet").with_action(ACTION_FILTER);
        let _ = app.update(event, &context);
        assert_eq!(app.filter(), "bet");
        assert_eq!(app.visible_items().len(), 1);
    }

    #[test]
    fn ctrl_r_refreshes() {
        let context = context();
        let mut app = DemoApp::init(&context);
        let chord = KeyChord::new(KeyCode::Char('r')).with_modifiers(Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        });
        let effects = app.update(Event::key(None, chord), &context);
        assert_eq!(app.items.len(), 4);
        assert_eq!(effects.len(), 1);
    }
}
