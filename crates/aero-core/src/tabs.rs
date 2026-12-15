//! Tab strip model: which tabs exist, which one is active, and what happens
//! when tabs are opened, closed or switched. No UI code lives here.

/// Stable identifier of a tab. Never reused within one [`TabStrip`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(u64);

#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub id: TabId,
    pub title: String,
    /// Address shown in the search bar; empty for a new tab.
    pub url: String,
}

/// What the caller should do after closing a tab.
#[derive(Debug, PartialEq, Eq)]
pub enum CloseOutcome {
    /// The tab was closed; other tabs remain.
    Closed,
    /// The last tab was closed: the window should close.
    LastTabClosed,
    /// No tab with that id.
    NotFound,
}

pub const NEW_TAB_TITLE: &str = "New Tab";

#[derive(Debug)]
pub struct TabStrip {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    /// Closed tabs that had a page, with where they were, newest last.
    closed: Vec<(usize, Tab)>,
}

/// How many closed tabs can be brought back.
const MAX_CLOSED: usize = 25;

impl Default for TabStrip {
    fn default() -> Self {
        Self::new()
    }
}

impl TabStrip {
    /// A strip with one empty "New Tab".
    pub fn new() -> Self {
        let mut strip = Self { tabs: Vec::new(), active: 0, next_id: 1, closed: Vec::new() };
        strip.open_new_tab();
        strip
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn is_active(&self, id: TabId) -> bool {
        self.active().is_some_and(|t| t.id == id)
    }

    /// Opens an empty tab right after the active one and activates it.
    pub fn open_new_tab(&mut self) -> TabId {
        self.open(NEW_TAB_TITLE, "")
    }

    /// Opens a tab right after the active one and activates it.
    pub fn open(&mut self, title: &str, url: &str) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        let at = if self.tabs.is_empty() { 0 } else { self.active + 1 };
        self.tabs.insert(at, Tab { id, title: title.to_owned(), url: url.to_owned() });
        self.active = at;
        id
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.active = i;
                true
            }
            None => false,
        }
    }

    /// Activates the next tab, wrapping around (Ctrl+Tab).
    pub fn activate_next(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + 1) % self.tabs.len();
        }
    }

    /// Activates the previous tab, wrapping around (Ctrl+Shift+Tab).
    pub fn activate_prev(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
        }
    }

    /// Closes a tab. Closing the active tab activates its right neighbour,
    /// or the left one when it was the last tab, like Chrome and Firefox.
    pub fn close(&mut self, id: TabId) -> CloseOutcome {
        let Some(i) = self.index_of(id) else { return CloseOutcome::NotFound };
        let tab = self.tabs.remove(i);
        if !tab.url.is_empty() {
            self.closed.push((i, tab));
            if self.closed.len() > MAX_CLOSED {
                self.closed.remove(0);
            }
        }
        if self.tabs.is_empty() {
            self.active = 0;
            return CloseOutcome::LastTabClosed;
        }
        if i < self.active || self.active >= self.tabs.len() {
            self.active -= 1;
        }
        CloseOutcome::Closed
    }

    /// Brings back the last closed tab where it was, and activates it (Ctrl+Shift+T).
    pub fn reopen(&mut self) -> Option<TabId> {
        let (at, tab) = self.closed.pop()?;
        let id = self.open(&tab.title, &tab.url);
        self.move_tab(id, at);
        Some(id)
    }

    pub fn close_active(&mut self) -> CloseOutcome {
        match self.active() {
            Some(t) => self.close(t.id),
            None => CloseOutcome::NotFound,
        }
    }

    /// Moves a tab to a new position (drag to reorder), keeping it active if it was.
    pub fn move_tab(&mut self, id: TabId, to: usize) -> bool {
        let Some(from) = self.index_of(id) else { return false };
        let to = to.min(self.tabs.len() - 1);
        let active_id = self.tabs[self.active].id;
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = self.index_of(active_id).unwrap_or(0);
        true
    }

    pub fn set_title(&mut self, id: TabId, title: &str) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.tabs[i].title = title.to_owned();
                true
            }
            None => false,
        }
    }

    pub fn set_url(&mut self, id: TabId, url: &str) -> bool {
        match self.index_of(id) {
            Some(i) => {
                self.tabs[i].url = url.to_owned();
                true
            }
            None => false,
        }
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(s: &TabStrip) -> Vec<&str> {
        s.tabs().iter().map(|t| t.title.as_str()).collect()
    }

    fn strip_abc() -> (TabStrip, TabId, TabId, TabId) {
        let mut s = TabStrip::new();
        let first = s.active().unwrap().id;
        s.set_title(first, "A");
        let b = s.open("B", "https://b.example");
        let c = s.open("C", "https://c.example");
        (s, first, b, c)
    }

    #[test]
    fn reopens_closed_tabs_newest_first_where_they_were() {
        let (mut s, a, b, c) = strip_abc();
        s.close(b);
        s.close(c);
        s.close(a); // "A" has no page: nothing to bring back
        let mut s2 = strip_abc().0;
        assert_eq!(s2.reopen(), None);
        assert_eq!(s.active(), None);
        assert!(s.reopen().is_some());
        assert_eq!(titles(&s), vec!["C"]);
        s.reopen();
        assert_eq!(titles(&s), vec!["C", "B"]);
        assert_eq!(s.active().unwrap().url, "https://b.example");
        assert_eq!(s.reopen(), None);
    }

    #[test]
    fn starts_with_one_new_tab() {
        let s = TabStrip::new();
        assert_eq!(titles(&s), vec![NEW_TAB_TITLE]);
        assert_eq!(s.active_index(), 0);
    }

    #[test]
    fn new_tab_opens_after_active_and_becomes_active() {
        let (mut s, a, _b, _c) = strip_abc();
        s.activate(a);
        let n = s.open_new_tab();
        assert_eq!(titles(&s), vec!["A", NEW_TAB_TITLE, "B", "C"]);
        assert!(s.is_active(n));
    }

    #[test]
    fn closing_active_activates_right_neighbour() {
        let (mut s, _a, b, c) = strip_abc();
        s.activate(b);
        assert_eq!(s.close(b), CloseOutcome::Closed);
        assert!(s.is_active(c));
    }

    #[test]
    fn closing_last_positioned_active_activates_left() {
        let (mut s, _a, b, c) = strip_abc();
        assert!(s.is_active(c));
        s.close(c);
        assert!(s.is_active(b));
    }

    #[test]
    fn closing_inactive_tab_left_of_active_keeps_active_tab() {
        let (mut s, a, _b, c) = strip_abc();
        s.close(a);
        assert!(s.is_active(c));
        assert_eq!(titles(&s), vec!["B", "C"]);
    }

    #[test]
    fn closing_only_tab_reports_last_tab_closed() {
        let mut s = TabStrip::new();
        assert_eq!(s.close_active(), CloseOutcome::LastTabClosed);
        assert!(s.is_empty());
        assert!(s.active().is_none());
    }

    #[test]
    fn closing_unknown_tab_is_not_found() {
        let (mut s, a, _, _) = strip_abc();
        s.close(a);
        assert_eq!(s.close(a), CloseOutcome::NotFound);
    }

    #[test]
    fn next_and_prev_wrap_around() {
        let (mut s, a, _b, c) = strip_abc();
        s.activate_next();
        assert!(s.is_active(a));
        s.activate_prev();
        assert!(s.is_active(c));
    }

    #[test]
    fn move_tab_keeps_active_tab() {
        let (mut s, a, b, c) = strip_abc();
        s.activate(b);
        assert!(s.move_tab(a, 99));
        assert_eq!(titles(&s), vec!["B", "C", "A"]);
        assert!(s.is_active(b));
        s.move_tab(c, 0);
        assert_eq!(titles(&s), vec!["C", "B", "A"]);
        assert!(s.is_active(b));
    }

    #[test]
    fn ids_are_never_reused() {
        let mut s = TabStrip::new();
        let a = s.active().unwrap().id;
        s.close(a);
        let b = s.open_new_tab();
        assert_ne!(a, b);
    }
}
