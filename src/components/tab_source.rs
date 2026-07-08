//! A shared, ordered set of tabs that a [`tab_panel`](super::tab_panel) renders.
//!
//! Both sides work on the same `TabSource`: the developer adds and removes tabs
//! (by their stable [`TabId`]), and the panel reorders them on a drag and tracks
//! the active tab. It is a cheap-clonable handle (like a [`Signal`](super::Signal)),
//! so keep one per panel and clone it into handlers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::signal::Signal;
use super::tab_id::TabId;

/// Hands out a unique strip-scroll key per panel, so several tab panels each keep
/// their own horizontal scroll offset in the engine's scroll store.
static NEXT_PANEL: AtomicU64 = AtomicU64::new(0);

/// A tab: its stable id and current title.
#[derive(Debug, Clone)]
pub struct Tab {
    /// The stable id (survives reordering).
    pub id: TabId,
    /// The display title.
    pub title: String,
}

/// A shared, ordered collection of tabs plus the active one. Clone it freely; all
/// clones share the same state and any change wakes the renderer.
#[derive(Clone)]
pub struct TabSource {
    tabs: Signal<Vec<Tab>>,
    active: Signal<Option<TabId>>,
    next: Arc<Mutex<u64>>,
    scroll_key: Arc<str>,
}

impl TabSource {
    /// An empty tab source.
    #[must_use]
    pub fn new() -> TabSource {
        let panel = NEXT_PANEL.fetch_add(1, Ordering::Relaxed);
        TabSource {
            tabs: Signal::detached(Vec::new()),
            active: Signal::detached(None),
            next: Arc::new(Mutex::new(0)),
            scroll_key: Arc::from(format!("tabstrip#{panel}").as_str()),
        }
    }

    /// The engine scroll-store key for this panel's horizontal strip scroll.
    pub(crate) fn scroll_key(&self) -> String {
        self.scroll_key.to_string()
    }

    /// Build a source from an ordered list of titles (the first becomes active).
    #[must_use]
    pub fn from_titles<I, S>(titles: I) -> TabSource
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let source = TabSource::new();
        for title in titles {
            source.push(title);
        }
        source
    }

    fn mint(&self) -> TabId {
        let mut next = match self.next.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let id = TabId(*next);
        *next = next.saturating_add(1);
        id
    }

    /// Append a tab and return its id. If it is the first tab, it becomes active.
    pub fn push(&self, title: impl Into<String>) -> TabId {
        let id = self.mint();
        self.tabs.update(|tabs| tabs.push(Tab { id, title: title.into() }));
        self.active.update(|active| {
            if active.is_none() {
                *active = Some(id);
            }
        });
        id
    }

    /// Remove the tab with `id`. If it was active, the active tab moves to the
    /// nearest remaining neighbour (or `None` when the last tab is removed).
    pub fn remove(&self, id: TabId) {
        let position = self.tabs.get().iter().position(|tab| tab.id == id);
        self.tabs.update(|tabs| tabs.retain(|tab| tab.id != id));
        if self.active.get() == Some(id) {
            let tabs = self.tabs.get();
            let next = position
                .and_then(|pos| tabs.get(pos).or_else(|| tabs.get(pos.saturating_sub(1))))
                .map(|tab| tab.id);
            self.active.set(next);
        }
    }

    /// Rename the tab with `id`.
    pub fn set_title(&self, id: TabId, title: impl Into<String>) {
        let title = title.into();
        self.tabs.update(|tabs| {
            if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) {
                tab.title = title;
            }
        });
    }

    /// The active tab's id, if any.
    #[must_use]
    pub fn active(&self) -> Option<TabId> {
        self.active.get()
    }

    /// Make the tab with `id` active (ignored if it is not in the source).
    pub fn set_active(&self, id: TabId) {
        if self.tabs.get().iter().any(|tab| tab.id == id) {
            self.active.set(Some(id));
        }
    }

    /// Activate the next tab (wrapping), e.g. for keyboard navigation.
    pub fn select_next(&self) {
        self.step_active(1);
    }

    /// Activate the previous tab (wrapping).
    pub fn select_prev(&self) {
        self.step_active(-1);
    }

    /// Move the active tab by `delta` positions, wrapping around.
    fn step_active(&self, delta: isize) {
        let tabs = self.tabs.get();
        let len = isize::try_from(tabs.len()).unwrap_or(0);
        if len == 0 {
            return;
        }
        let current = self
            .active
            .get()
            .and_then(|id| tabs.iter().position(|tab| tab.id == id))
            .and_then(|pos| isize::try_from(pos).ok())
            .unwrap_or(0);
        let next = (current + delta).rem_euclid(len);
        if let Some(tab) = usize::try_from(next).ok().and_then(|n| tabs.get(n)) {
            self.active.set(Some(tab.id));
        }
    }

    /// The tabs in order (id + title), e.g. to build one content pane per tab.
    #[must_use]
    pub fn tabs(&self) -> Vec<Tab> {
        self.tabs.get()
    }

    /// The number of tabs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tabs.get().len()
    }

    /// Whether there are no tabs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tabs.get().is_empty()
    }

    /// The titles in order (a render snapshot for the panel).
    pub(crate) fn titles(&self) -> Vec<String> {
        self.tabs.get().into_iter().map(|tab| tab.title).collect()
    }

    /// The active tab's position, if any (a render snapshot for the panel).
    pub(crate) fn active_index(&self) -> Option<usize> {
        let active = self.active.get()?;
        self.tabs.get().iter().position(|tab| tab.id == active)
    }

    /// Make the tab at position `pos` active (panel click handling).
    pub(crate) fn select_at(&self, pos: usize) {
        if let Some(tab) = self.tabs.get().get(pos) {
            self.active.set(Some(tab.id));
        }
    }

    /// Close the tab at position `pos` (panel `✕` handling).
    pub(crate) fn close_at(&self, pos: usize) {
        if let Some(tab) = self.tabs.get().get(pos) {
            self.remove(tab.id);
        }
    }

    /// Move the tab at `from` to position `to` (panel drag handling). The active
    /// tab is tracked by id, so it stays on the same tab across the move.
    pub(crate) fn reorder(&self, from: usize, to: usize) {
        self.tabs.update(|tabs| {
            if from < tabs.len() && to < tabs.len() {
                let tab = tabs.remove(from);
                tabs.insert(to, tab);
            }
        });
    }
}

impl Default for TabSource {
    fn default() -> Self {
        TabSource::new()
    }
}
