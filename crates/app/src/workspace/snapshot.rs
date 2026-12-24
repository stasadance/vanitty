//! Turns a window's tabs into the form saved sessions keep, and back.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use vanitty_host::session::{Group, Pane, SNAPSHOT_VERSION, WindowSnapshot};

use super::tabs::Tabs;
use super::tree::{Node, PaneId, Split};

/// A new name, unique across runs. `prefix` says what it names: `g` for
/// groups, `s` for panes.
pub fn uid(prefix: &str) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let count = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{millis:x}-{count:x}")
}

/// Saves `tabs`, with `describe` giving each pane's content.
pub fn save(tabs: &Tabs, mut describe: impl FnMut(&PaneId) -> Pane) -> WindowSnapshot {
    let mut snapshot = WindowSnapshot {
        version: SNAPSHOT_VERSION,
        tabs: Vec::new(),
        active_root: None,
        active_sessions: BTreeMap::new(),
        groups: BTreeMap::new(),
        panes: BTreeMap::new(),
    };
    for tab in tabs.iter() {
        let root = add_group(&mut snapshot.groups, &tab.root, None);
        snapshot
            .active_sessions
            .insert(root.clone(), tab.active.as_str().to_owned());
        snapshot.tabs.push(root);
    }
    snapshot.active_root = snapshot.tabs.get(tabs.active_index()).cloned();
    for pane in tabs.panes() {
        snapshot
            .panes
            .insert(pane.as_str().to_owned(), describe(&pane));
    }
    snapshot
}

fn add_group(groups: &mut BTreeMap<String, Group>, node: &Node, parent: Option<&str>) -> String {
    let id = uid("g");
    let mut group = Group {
        uid: id.clone(),
        session_uid: None,
        parent_uid: parent.map(str::to_owned),
        direction: None,
        sizes: None,
        children: Vec::new(),
    };
    match node {
        Node::Pane(pane) => group.session_uid = Some(pane.as_str().to_owned()),
        Node::Split(split) => {
            group.direction = Some(split.direction);
            group.sizes = Some(split.sizes.clone());
            group.children = split
                .children
                .iter()
                .map(|child| add_group(groups, child, Some(&id)))
                .collect();
        }
    }
    groups.insert(id.clone(), group);
    id
}

/// The panes under a saved group, or None when it holds none. `open` gives
/// each saved pane its id in this window.
pub fn node(
    snapshot: &WindowSnapshot,
    group: &str,
    open: &mut impl FnMut(&str, &Pane) -> PaneId,
) -> Option<Node> {
    let group = snapshot.groups.get(group)?;
    if let Some(pane) = &group.session_uid {
        return Some(Node::Pane(open(pane, snapshot.panes.get(pane)?)));
    }
    let mut children: Vec<Node> = group
        .children
        .iter()
        .filter_map(|child| node(snapshot, child, open))
        .collect();
    if children.len() < 2 {
        return children.pop();
    }
    let direction = group.direction?;
    Some(Node::Split(Split::new(
        direction,
        children,
        group.sizes.clone(),
    )))
}

#[cfg(test)]
mod tests {
    use super::super::tree::Direction;
    use super::*;

    fn describe(pane: &PaneId) -> Pane {
        Pane {
            profile: "default".into(),
            title: pane.as_str().to_uppercase(),
            cwd: None,
            screen: None,
            dividers: None,
        }
    }

    #[test]
    fn round_trips() {
        let id = PaneId::new;
        let mut tabs = Tabs::default();
        tabs.push(Node::Pane(id("a")), None);
        tabs.push(Node::Pane(id("b")), None);
        tabs.jump(Some(1));
        tabs.split(&id("b"), &id("c"), Direction::Vertical);
        tabs.split(&id("c"), &id("d"), Direction::Horizontal);
        tabs.active_mut()
            .and_then(|t| t.root.split_at(&[]))
            .unwrap()
            .drag_divider(0, 0.25);

        let saved = save(&tabs, describe);
        assert!(saved.is_valid());
        assert_eq!(saved.panes["c"].title, "C");
        assert_eq!(saved.active_root.as_ref(), saved.tabs.last());

        let mut back = Tabs::default();
        for tab in &saved.tabs {
            let root = node(&saved, tab, &mut |pane, _| PaneId::new(pane)).unwrap();
            back.push(root, saved.active_sessions.get(tab).map(|p| id(p)));
        }
        back.jump(Some(1));
        let roots = |tabs: &Tabs| tabs.iter().map(|t| t.root.clone()).collect::<Vec<_>>();
        assert_eq!(roots(&back), roots(&tabs));
        assert_eq!(back.active_pane(), tabs.active_pane());
    }

    #[test]
    fn ids_are_unique_history_names() {
        let (a, b) = (uid("s"), uid("s"));
        assert_ne!(a, b);
        assert!(vanitty_host::history::is_valid_pane_id(&a));
    }
}
