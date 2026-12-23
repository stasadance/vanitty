//! The open tabs of every window, kept on disk so the next launch can reopen
//! them. Each window builds its own [`WindowSnapshot`]; the [`SessionStore`]
//! holds the latest one per window and writes them all to `session.json`.
//!
//! Like Chrome, it keeps the last few runs' sessions. Each reopen brings back
//! the newest one not yet reopened. Windows not worth keeping (one untouched
//! tab) should save `None`, so a run with only those doesn't push out a real
//! session.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fsutil::write_atomic;

const FILE: &str = "session.json";
/// How many past sessions to keep.
const HISTORY: usize = 5;
/// The only snapshot format so far.
pub const SNAPSHOT_VERSION: u32 = 1;

/// How a group lays out its children: side by side (`Vertical` dividers) or
/// stacked (`Horizontal` dividers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// A node of a tab's pane tree: one pane (`session_uid`), or a split of
/// `children` along `direction`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub uid: String,
    /// The pane shown here, for a leaf.
    pub session_uid: Option<String>,
    pub parent_uid: Option<String>,
    pub direction: Option<Direction>,
    /// Each child's share of the space, summing to 1. None for equal shares.
    pub sizes: Option<Vec<f64>>,
    pub children: Vec<String>,
}

/// A line drawn between the restored screen and new output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Divider {
    /// Rows above the cursor.
    pub rows: u32,
    /// When it was drawn, in ms since the Unix epoch.
    pub at: u64,
}

/// One terminal pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pane {
    pub profile: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The screen's text from the last run. Saved layouts leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dividers: Option<Vec<Divider>>,
}

/// What one window saves so the next launch can reopen it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSnapshot {
    pub version: u32,
    /// Root group of each tab, in order.
    pub tabs: Vec<String>,
    pub active_root: Option<String>,
    /// Focused pane of each tab, by root group.
    pub active_sessions: BTreeMap<String, String>,
    pub groups: BTreeMap<String, Group>,
    pub panes: BTreeMap<String, Pane>,
}

impl WindowSnapshot {
    /// Whether this can be opened: a known version, at least one tab, and
    /// every tab, child and pane it names present.
    pub fn is_valid(&self) -> bool {
        self.version == SNAPSHOT_VERSION
            && !self.tabs.is_empty()
            && self.tabs.iter().all(|t| self.groups.contains_key(t))
            && self.groups.values().all(|g| match &g.session_uid {
                Some(pane) => self.panes.contains_key(pane),
                None => g.children.iter().all(|c| self.groups.contains_key(c)),
            })
    }

    /// Panes of the tree under `group`, in order.
    pub fn panes_in(&self, group: &str) -> Vec<&str> {
        let mut out = Vec::new();
        self.collect_panes(group, &mut out);
        out
    }

    fn collect_panes<'a>(&'a self, group: &str, out: &mut Vec<&'a str>) {
        let Some(g) = self.groups.get(group) else {
            return;
        };
        match &g.session_uid {
            Some(pane) => out.push(pane),
            None => {
                for child in &g.children {
                    self.collect_panes(child, out);
                }
            }
        }
    }
}

/// `session.json`. Windows are kept as raw JSON so one that no longer parses
/// doesn't lose the rest.
#[derive(Default, Serialize, Deserialize)]
struct SessionFile {
    windows: Vec<Value>,
    /// Earlier runs' windows, newest first.
    #[serde(default)]
    history: Vec<Vec<Value>>,
}

fn typed(windows: Vec<Value>) -> Vec<WindowSnapshot> {
    windows
        .into_iter()
        .filter_map(|w| serde_json::from_value::<WindowSnapshot>(w).ok())
        .filter(WindowSnapshot::is_valid)
        .collect()
}

/// A window, by its creation order. Saved windows reopen in this order.
pub type WindowId = u32;

#[derive(Default)]
struct Inner {
    /// Latest snapshot of each open window.
    windows: BTreeMap<WindowId, WindowSnapshot>,
    /// Past sessions not reopened yet, newest first.
    history: VecDeque<Vec<WindowSnapshot>>,
    /// Whether the startup session was asked for yet.
    started: bool,
    /// Set while quitting, so closing every window doesn't forget them.
    quitting: bool,
}

/// The saved sessions. Share it between windows; every method locks.
pub struct SessionStore {
    path: PathBuf,
    inner: Mutex<Inner>,
}

impl SessionStore {
    /// Reads `<config_dir>/session.json`, and deletes the shell history of
    /// panes no saved session can reopen.
    pub fn load(config_dir: &Path) -> Self {
        let path = config_dir.join(FILE);
        let saved: SessionFile = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut history: VecDeque<_> = saved
            .history
            .into_iter()
            .map(typed)
            .filter(|s| !s.is_empty())
            .collect();
        let windows = typed(saved.windows);
        if !windows.is_empty() {
            history.push_front(windows);
        }
        history.truncate(HISTORY);
        let panes: HashSet<&str> = history
            .iter()
            .flatten()
            .flat_map(|w| w.panes.keys().map(String::as_str))
            .collect();
        crate::history::prune(config_dir, &panes);
        Self {
            path,
            inner: Mutex::new(Inner {
                history,
                ..Inner::default()
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, inner: &Inner) -> io::Result<()> {
        let file = SessionFile {
            windows: inner
                .windows
                .values()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()?,
            history: inner
                .history
                .iter()
                .map(|s| s.iter().map(serde_json::to_value).collect())
                .collect::<Result<_, _>>()?,
        };
        write_atomic(&self.path, &serde_json::to_vec(&file)?)
    }

    /// The windows to open at launch. Only the first call can return any,
    /// and only with `restore` on (the user's "restore session" setting):
    /// then it takes the newest past session, like [`Self::reopen`].
    pub fn take_startup(&self, restore: bool) -> Option<Vec<WindowSnapshot>> {
        let mut inner = self.lock();
        let first = !std::mem::replace(&mut inner.started, true);
        if restore && first {
            inner.history.pop_front()
        } else {
            None
        }
    }

    /// Takes the newest past session not reopened yet, one snapshot per
    /// window. None when there's none left.
    pub fn reopen(&self) -> Option<Vec<WindowSnapshot>> {
        let mut inner = self.lock();
        inner.started = true;
        inner.history.pop_front()
    }

    /// How many past sessions can still be reopened.
    pub fn reopenable(&self) -> usize {
        self.lock().history.len()
    }

    /// Stores `window`'s latest snapshot, or forgets the window with `None`
    /// (such as when it holds one untouched tab), and writes the file.
    pub fn save(&self, window: WindowId, snapshot: Option<WindowSnapshot>) -> io::Result<()> {
        let mut inner = self.lock();
        match snapshot {
            Some(s) => inner.windows.insert(window, s),
            None => inner.windows.remove(&window),
        };
        self.write(&inner)
    }

    /// A window closed. When others stay open and Vanitty isn't quitting,
    /// it is forgotten; the last window is kept for the next launch.
    pub fn window_closed(&self, window: WindowId, others_open: bool) -> io::Result<()> {
        let mut inner = self.lock();
        if inner.quitting || !others_open {
            return Ok(());
        }
        if inner.windows.remove(&window).is_some() {
            self.write(&inner)?;
        }
        Ok(())
    }

    /// Vanitty is quitting: windows closing from now on are kept.
    pub fn set_quitting(&self) {
        self.lock().quitting = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::Scratch;

    fn snapshot(pane: &str) -> WindowSnapshot {
        let group = format!("g-{pane}");
        WindowSnapshot {
            version: SNAPSHOT_VERSION,
            tabs: vec![group.clone()],
            active_root: Some(group.clone()),
            active_sessions: BTreeMap::from([(group.clone(), pane.to_owned())]),
            groups: BTreeMap::from([(
                group.clone(),
                Group {
                    uid: group,
                    session_uid: Some(pane.to_owned()),
                    parent_uid: None,
                    direction: None,
                    sizes: None,
                    children: Vec::new(),
                },
            )]),
            panes: BTreeMap::from([(
                pane.to_owned(),
                Pane {
                    profile: "Default".into(),
                    title: "zsh".into(),
                    cwd: Some("/tmp".into()),
                    screen: Some("$ ls".into()),
                    dividers: Some(vec![Divider {
                        rows: 3,
                        at: 1_700_000_000_000,
                    }]),
                },
            )]),
        }
    }

    #[test]
    fn reads_the_webview_format() {
        let json = r#"{"version":1,"tabs":["g1"],"activeRoot":"g1","activeSessions":{"g1":"s1"},
            "groups":{"g1":{"uid":"g1","sessionUid":null,"parentUid":null,"direction":"vertical","sizes":[0.5,0.5],"children":["g2","g3"]},
                      "g2":{"uid":"g2","sessionUid":"s1","parentUid":"g1","direction":null,"sizes":null,"children":[]},
                      "g3":{"uid":"g3","sessionUid":"s2","parentUid":"g1","direction":null,"sizes":null,"children":[]}},
            "panes":{"s1":{"profile":"Default","title":"a","cwd":"/tmp"},"s2":{"profile":"Default","title":"b","screen":"x","dividers":[{"rows":2,"at":5}]}}}"#;
        let snap: WindowSnapshot = serde_json::from_str(json).unwrap();
        assert!(snap.is_valid());
        assert_eq!(snap.panes_in("g1"), ["s1", "s2"]);
        assert_eq!(snap.groups["g1"].direction, Some(Direction::Vertical));
        let round: WindowSnapshot =
            serde_json::from_value(serde_json::to_value(&snap).unwrap()).unwrap();
        assert_eq!(round, snap);
    }

    #[test]
    fn invalid_snapshots_are_rejected() {
        let mut snap = snapshot("s1");
        snap.panes.clear();
        assert!(!snap.is_valid());
        let mut snap = snapshot("s1");
        snap.tabs.clear();
        assert!(!snap.is_valid());
        let mut snap = snapshot("s1");
        snap.version = 2;
        assert!(!snap.is_valid());
    }

    #[test]
    fn keeps_the_last_runs() {
        let s = Scratch::new("session-runs");
        for run in 0..7 {
            let store = SessionStore::load(s.path());
            store.save(1, Some(snapshot(&format!("s{run}")))).unwrap();
        }
        let store = SessionStore::load(s.path());
        assert_eq!(store.reopenable(), HISTORY);
        let newest = store.take_startup(true).unwrap();
        assert!(newest[0].panes.contains_key("s6"));
        assert!(store.take_startup(true).is_none());
        let next = store.reopen().unwrap();
        assert!(next[0].panes.contains_key("s5"));
    }

    #[test]
    fn startup_without_restore_keeps_history() {
        let s = Scratch::new("session-norestore");
        SessionStore::load(s.path())
            .save(1, Some(snapshot("s1")))
            .unwrap();
        let store = SessionStore::load(s.path());
        assert!(store.take_startup(false).is_none());
        assert!(store.reopen().is_some());
        assert!(store.reopen().is_none());
    }

    #[test]
    fn closing_a_window_forgets_it_unless_last_or_quitting() {
        let s = Scratch::new("session-close");
        let store = SessionStore::load(s.path());
        store.save(1, Some(snapshot("a"))).unwrap();
        store.save(2, Some(snapshot("b"))).unwrap();
        store.save(3, Some(snapshot("c"))).unwrap();
        store.window_closed(1, true).unwrap();
        store.window_closed(2, false).unwrap();
        store.set_quitting();
        store.window_closed(3, true).unwrap();
        let reopened = SessionStore::load(s.path()).reopen().unwrap();
        let panes: Vec<_> = reopened.iter().flat_map(|w| w.panes.keys()).collect();
        assert_eq!(panes, ["b", "c"]);
    }

    #[test]
    fn broken_windows_dont_lose_the_rest() {
        let s = Scratch::new("session-broken");
        let good = serde_json::to_value(snapshot("s1")).unwrap();
        let file = serde_json::json!({"windows": [{"version": 1, "tabs": 3}, good]});
        std::fs::write(s.path().join(FILE), file.to_string()).unwrap();
        let windows = SessionStore::load(s.path()).reopen().unwrap();
        assert_eq!(windows.len(), 1);
    }

    #[test]
    fn prunes_history_of_forgotten_panes() {
        let s = Scratch::new("session-prune");
        SessionStore::load(s.path())
            .save(1, Some(snapshot("s1")))
            .unwrap();
        let history = s.path().join("history");
        std::fs::create_dir_all(&history).unwrap();
        std::fs::write(history.join("s1"), "ls\n").unwrap();
        std::fs::write(history.join("gone"), "ls\n").unwrap();
        SessionStore::load(s.path());
        assert!(history.join("s1").exists());
        assert!(!history.join("gone").exists());
    }
}
