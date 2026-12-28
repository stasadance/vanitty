//! The tabs of one window, each with its tree of panes. No UI here.

use super::tree::{Direction, Node, PaneId, Side};

/// Names a tab while its window is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: TabId,
    pub root: Node,
    /// The pane that has focus when this tab is shown.
    pub active: PaneId,
}

/// Every tab in order, and which one shows. Empty only while the window
/// opens and closes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabs {
    list: Vec<Tab>,
    active: usize,
    next: u64,
}

fn step(index: usize, delta: isize, len: usize) -> usize {
    index.wrapping_add_signed(delta).wrapping_add(len) % len
}

impl Tabs {
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Tab> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn active(&self) -> Option<&Tab> {
        self.list.get(self.active)
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active_pane(&self) -> Option<&PaneId> {
        self.active().map(|tab| &tab.active)
    }

    pub fn active_mut(&mut self) -> Option<&mut Tab> {
        self.list.get_mut(self.active)
    }

    pub fn get(&self, id: TabId) -> Option<&Tab> {
        self.list.iter().find(|t| t.id == id)
    }

    pub fn index_of(&self, id: TabId) -> Option<usize> {
        self.list.iter().position(|t| t.id == id)
    }

    /// Every pane of every tab.
    pub fn panes(&self) -> Vec<PaneId> {
        self.list.iter().flat_map(|t| t.root.panes()).collect()
    }

    /// Adds a tab at the end without showing it. `active` falls back to the
    /// first pane when it isn't in `root`.
    pub fn push(&mut self, root: Node, active: Option<PaneId>) -> Option<TabId> {
        let active = active
            .filter(|p| root.contains(p))
            .or_else(|| root.panes().into_iter().next())?;
        let id = TabId(self.next);
        self.next += 1;
        self.list.push(Tab { id, root, active });
        Some(id)
    }

    /// Shows a tab. False when it's gone.
    pub fn select(&mut self, id: TabId) -> bool {
        let index = self.index_of(id);
        if let Some(index) = index {
            self.active = index;
        }
        index.is_some()
    }

    /// Shows the tab at `index`, or the last one for `None`.
    pub fn jump(&mut self, index: Option<usize>) -> bool {
        let index = index.unwrap_or(self.list.len().saturating_sub(1));
        let exists = index < self.list.len();
        if exists {
            self.active = index;
        }
        exists
    }

    /// Shows the tab `delta` places along, wrapping around.
    pub fn cycle(&mut self, delta: isize) {
        if !self.list.is_empty() {
            self.active = step(self.active, delta, self.list.len());
        }
    }

    /// Moves a tab to `index`, keeping the shown tab shown.
    pub fn reorder(&mut self, id: TabId, index: usize) -> bool {
        let Some(from) = self.index_of(id) else {
            return false;
        };
        let index = index.min(self.list.len() - 1);
        if from == index {
            return false;
        }
        let shown = self.list[self.active].id;
        let tab = self.list.remove(from);
        self.list.insert(index, tab);
        self.select(shown)
    }

    /// Makes `pane` its tab's active one and shows the tab. True when that
    /// changed anything.
    pub fn focus_pane(&mut self, pane: &PaneId) -> bool {
        let Some(index) = self.list.iter().position(|t| t.root.contains(pane)) else {
            return false;
        };
        let tab = &mut self.list[index];
        if self.active == index && tab.active == *pane {
            return false;
        }
        tab.active = pane.clone();
        self.active = index;
        true
    }

    /// Focuses the pane `delta` places along in visual order, wrapping.
    pub fn cycle_pane(&mut self, delta: isize) {
        if let Some(tab) = self.active_mut() {
            let panes = tab.root.panes();
            if let Some(index) = panes.iter().position(|p| *p == tab.active) {
                tab.active = panes[step(index, delta, panes.len())].clone();
            }
        }
    }

    /// Focuses the pane on that side of the active one. False when there is
    /// none.
    pub fn focus_beside(&mut self, side: Side) -> bool {
        let beside = self
            .active()
            .and_then(|tab| tab.root.beside(&tab.active, side));
        beside.is_some_and(|pane| self.focus_pane(&pane))
    }

    /// Splits `target`'s pane and focuses the new one.
    pub fn split(&mut self, target: &PaneId, new: &PaneId, direction: Direction) -> bool {
        let Some(tab) = self.list.iter_mut().find(|t| t.root.contains(target)) else {
            return false;
        };
        let done = tab.root.split(target, new.clone(), direction);
        done && self.focus_pane(new)
    }

    /// Takes a pane out. The next pane in its tab gets focus, or the tab
    /// closes when it was the last. False when it isn't here.
    pub fn close_pane(&mut self, pane: &PaneId) -> bool {
        let Some(index) = self.list.iter().position(|t| t.root.contains(pane)) else {
            return false;
        };
        let tab = &mut self.list[index];
        let place = tab.root.panes().iter().position(|p| p == pane);
        if let Some(root) = tab.root.clone().without(pane) {
            tab.root = root;
            if tab.active == *pane {
                let left = tab.root.panes();
                tab.active = left[place.unwrap_or(0).min(left.len() - 1)].clone();
            }
        } else {
            self.list.remove(index);
            // Keep the shown tab shown; a closed one makes way for the next.
            if index < self.active || self.active >= self.list.len() {
                self.active = self.active.saturating_sub(1);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(name: &str) -> PaneId {
        PaneId::new(name)
    }

    fn tabs(names: &[&str]) -> Tabs {
        let mut tabs = Tabs::default();
        for name in names {
            tabs.push(Node::Pane(id(name)), None);
        }
        tabs
    }

    fn order(tabs: &Tabs) -> Vec<String> {
        tabs.panes().iter().map(|p| p.as_str().to_owned()).collect()
    }

    fn shown(tabs: &Tabs) -> &str {
        tabs.active_pane().map_or("", PaneId::as_str)
    }

    #[test]
    fn cycles_and_jumps() {
        let mut t = tabs(&["a", "b", "c"]);
        t.cycle(-1);
        assert_eq!(shown(&t), "c");
        t.cycle(1);
        assert_eq!(shown(&t), "a");
        assert!(t.jump(Some(1)));
        assert_eq!(shown(&t), "b");
        assert!(!t.jump(Some(7)));
        assert_eq!(shown(&t), "b");
        assert!(t.jump(None));
        assert_eq!(shown(&t), "c");
        Tabs::default().cycle(1);
        assert!(!Tabs::default().jump(None));
    }

    #[test]
    fn reordering_keeps_the_shown_tab() {
        let mut t = tabs(&["a", "b", "c"]);
        let first = t.iter().next().unwrap().id;
        t.jump(Some(1));
        assert!(t.reorder(first, 9));
        assert_eq!(order(&t), ["b", "c", "a"]);
        assert_eq!(shown(&t), "b");
        assert!(!t.reorder(first, 2));
        assert!(t.reorder(first, 0));
        assert_eq!(order(&t), ["a", "b", "c"]);
        assert_eq!(shown(&t), "b");
    }

    #[test]
    fn closing_tabs_moves_to_a_neighbor() {
        let mut t = tabs(&["a", "b", "c"]);
        t.jump(Some(1));
        assert!(t.close_pane(&id("a")));
        assert_eq!(shown(&t), "b");
        assert!(t.close_pane(&id("b")));
        assert_eq!(shown(&t), "c");
        assert!(t.close_pane(&id("c")));
        assert!(t.is_empty() && t.active().is_none());
        assert!(!t.close_pane(&id("c")));
    }

    #[test]
    fn panes_cycle_in_visual_order() {
        let mut t = tabs(&["a"]);
        t.split(&id("a"), &id("c"), Direction::Vertical);
        t.split(&id("a"), &id("b"), Direction::Horizontal);
        assert_eq!(order(&t), ["a", "b", "c"]);
        assert_eq!(shown(&t), "b");
        t.cycle_pane(1);
        assert_eq!(shown(&t), "c");
        t.cycle_pane(1);
        assert_eq!(shown(&t), "a");
        t.cycle_pane(-1);
        assert_eq!(shown(&t), "c");
    }

    #[test]
    fn closing_a_pane_focuses_the_next() {
        let mut t = tabs(&["a"]);
        t.split(&id("a"), &id("b"), Direction::Vertical);
        t.split(&id("b"), &id("c"), Direction::Vertical);
        t.focus_pane(&id("b"));
        t.close_pane(&id("b"));
        assert_eq!(shown(&t), "c");
        t.close_pane(&id("c"));
        assert_eq!(shown(&t), "a");
        assert!(!t.focus_pane(&id("a")));
    }

    #[test]
    fn a_pane_in_another_tab_brings_it_forward() {
        let mut t = tabs(&["a", "b"]);
        t.split(&id("a"), &id("c"), Direction::Vertical);
        t.jump(Some(1));
        assert!(t.focus_pane(&id("c")));
        assert_eq!((t.active_index(), shown(&t)), (0, "c"));
        assert_eq!(t.iter().nth(1).unwrap().active, id("b"));
    }

    #[test]
    fn an_unknown_active_pane_falls_back() {
        let mut t = Tabs::default();
        t.push(Node::Pane(id("a")), Some(id("x")));
        assert_eq!(shown(&t), "a");
    }
}
