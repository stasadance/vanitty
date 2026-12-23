//! Saved layouts: a window's tabs and splits, kept by name in
//! `layouts.json` (`{"layouts": [{"name": …, "tabs": [LayoutNode…]}]}`) to
//! open again later.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vanitty_config::files::{Access, write_atomic};
use vanitty_config::jsonc;

use crate::session::{Direction, Group, Pane, SNAPSHOT_VERSION, WindowSnapshot};

const FILE: &str = "layouts.json";

/// How a split lays out its panes, like Split Right and Split Down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitDirection {
    /// Side by side.
    Right,
    /// Stacked.
    Down,
}

impl From<SplitDirection> for Direction {
    fn from(split: SplitDirection) -> Self {
        match split {
            SplitDirection::Right => Direction::Vertical,
            SplitDirection::Down => Direction::Horizontal,
        }
    }
}

impl From<Direction> for SplitDirection {
    fn from(direction: Direction) -> Self {
        match direction {
            Direction::Vertical => SplitDirection::Right,
            Direction::Horizontal => SplitDirection::Down,
        }
    }
}

/// One terminal in a saved layout.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutPane {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// None for the default profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Panes side by side or stacked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutSplit {
    pub split: SplitDirection,
    /// Relative sizes of `panes`; any scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes: Option<Vec<f64>>,
    pub panes: Vec<LayoutNode>,
}

/// A pane or a split of more nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LayoutNode {
    Split(LayoutSplit),
    Pane(LayoutPane),
}

impl LayoutNode {
    /// Terminals in this node.
    pub fn pane_count(&self) -> usize {
        match self {
            Self::Split(s) if !s.panes.is_empty() => s.panes.iter().map(Self::pane_count).sum(),
            _ => 1,
        }
    }

    fn first_folder(&self) -> Option<&str> {
        match self {
            Self::Split(s) => s.panes.iter().find_map(Self::first_folder),
            Self::Pane(p) => p.cwd.as_deref().filter(|c| !c.is_empty()),
        }
    }
}

/// A window's tabs and splits, saved by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub tabs: Vec<LayoutNode>,
}

#[derive(Serialize)]
struct LayoutsFile<'a> {
    layouts: &'a [Layout],
}

fn path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE)
}

/// Layouts from a file's text. Entries without a name or tabs are skipped.
fn parse(text: &str) -> Result<Vec<Layout>, jsonc::ParseError> {
    let value: Value = jsonc::parse(text)?;
    let layouts = match value.get("layouts") {
        Some(Value::Array(list)) => list
            .iter()
            .filter_map(|l| Layout::deserialize(l).ok())
            .filter(|l| !l.tabs.is_empty())
            .collect(),
        _ => Vec::new(),
    };
    Ok(layouts)
}

/// The saved layouts; none when the file is missing or broken.
pub fn load(config_dir: &Path) -> Vec<Layout> {
    std::fs::read_to_string(path(config_dir))
        .ok()
        .and_then(|t| parse(&t).ok())
        .unwrap_or_default()
}

/// Replaces the saved layouts.
pub fn save(config_dir: &Path, layouts: &[Layout]) -> io::Result<()> {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(
        &mut out,
        serde_json::ser::PrettyFormatter::with_indent(b"    "),
    );
    LayoutsFile { layouts }.serialize(&mut ser)?;
    out.push(b'\n');
    write_atomic(&path(config_dir), &out, Access::Keep)
}

/// Rewrites the file with `change` applied to what's on disk now. Updates
/// run one at a time, so two can't lose each other's change. A file that
/// exists but doesn't parse is left alone and reported as `InvalidData`.
pub fn update(
    config_dir: &Path,
    change: impl FnOnce(Vec<Layout>) -> Vec<Layout>,
) -> io::Result<Vec<Layout>> {
    static WRITES: Mutex<()> = Mutex::new(());
    let _guard = WRITES.lock().unwrap_or_else(PoisonError::into_inner);
    let current = match std::fs::read_to_string(path(config_dir)) {
        Ok(text) => parse(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let layouts = change(current);
    save(config_dir, &layouts)?;
    Ok(layouts)
}

impl Layout {
    /// The tabs and splits of `snapshot` as a layout. Panes on
    /// `default_profile` leave their profile out, so they follow the default
    /// if it changes. Sizes are rounded to three places.
    pub fn from_snapshot(name: String, snapshot: &WindowSnapshot, default_profile: &str) -> Self {
        fn node(snap: &WindowSnapshot, group: &Group, default_profile: &str) -> LayoutNode {
            if let Some(pane) = &group.session_uid {
                let pane = snap.panes.get(pane);
                return LayoutNode::Pane(LayoutPane {
                    cwd: pane.and_then(|p| p.cwd.clone()),
                    profile: pane
                        .map(|p| p.profile.clone())
                        .filter(|p| p != default_profile),
                });
            }
            LayoutNode::Split(LayoutSplit {
                split: group.direction.unwrap_or(Direction::Vertical).into(),
                sizes: group
                    .sizes
                    .as_ref()
                    .map(|s| s.iter().map(|x| (x * 1000.0).round() / 1000.0).collect()),
                panes: group
                    .children
                    .iter()
                    .filter_map(|c| snap.groups.get(c))
                    .map(|g| node(snap, g, default_profile))
                    .collect(),
            })
        }
        Self {
            name,
            tabs: snapshot
                .tabs
                .iter()
                .filter_map(|t| snapshot.groups.get(t))
                .map(|g| node(snapshot, g, default_profile))
                .collect(),
        }
    }

    /// A snapshot that opens this layout, with fresh ids from `uid` (given a
    /// prefix: `g` for groups, `s` for panes). Panes without a profile get
    /// `default_profile`; a split of one is just that pane; sizes are scaled
    /// to sum to 1, or dropped when they don't fit.
    pub fn to_snapshot(
        &self,
        default_profile: &str,
        mut uid: impl FnMut(&str) -> String,
    ) -> WindowSnapshot {
        struct Builder<'a, F> {
            snap: WindowSnapshot,
            default_profile: &'a str,
            uid: F,
        }
        impl<F: FnMut(&str) -> String> Builder<'_, F> {
            fn add(&mut self, node: &LayoutNode, parent: Option<&str>) -> String {
                let children = match node {
                    LayoutNode::Split(s) if s.panes.len() == 1 => {
                        return self.add(&s.panes[0], parent);
                    }
                    LayoutNode::Split(s) if !s.panes.is_empty() => Some(s),
                    _ => None,
                };
                let mut group = Group {
                    uid: (self.uid)("g"),
                    session_uid: None,
                    parent_uid: parent.map(str::to_owned),
                    direction: None,
                    sizes: None,
                    children: Vec::new(),
                };
                if let Some(split) = children {
                    group.direction = Some(split.split.into());
                    group.children = split
                        .panes
                        .iter()
                        .map(|c| self.add(c, Some(&group.uid)))
                        .collect();
                    group.sizes = split
                        .sizes
                        .as_ref()
                        .filter(|s| s.len() == split.panes.len())
                        .and_then(|s| {
                            let total: f64 = s.iter().sum();
                            (total > 0.0).then(|| s.iter().map(|x| x / total).collect())
                        });
                } else {
                    let pane = match node {
                        LayoutNode::Pane(p) => p.clone(),
                        LayoutNode::Split(_) => LayoutPane::default(),
                    };
                    let id = (self.uid)("s");
                    self.snap.panes.insert(
                        id.clone(),
                        Pane {
                            profile: pane
                                .profile
                                .unwrap_or_else(|| self.default_profile.to_owned()),
                            title: String::new(),
                            cwd: pane.cwd,
                            screen: None,
                            dividers: None,
                        },
                    );
                    group.session_uid = Some(id);
                }
                let id = group.uid.clone();
                self.snap.groups.insert(id.clone(), group);
                id
            }
        }

        let mut b = Builder {
            snap: WindowSnapshot {
                version: SNAPSHOT_VERSION,
                tabs: Vec::new(),
                active_root: None,
                active_sessions: BTreeMap::new(),
                groups: BTreeMap::new(),
                panes: BTreeMap::new(),
            },
            default_profile,
            uid: &mut uid,
        };
        for tab in &self.tabs {
            let root = b.add(tab, None);
            b.snap.tabs.push(root);
        }
        let mut snap = b.snap;
        for tab in &snap.tabs {
            if let Some(&first) = snap.panes_in(tab).first() {
                snap.active_sessions.insert(tab.clone(), first.to_owned());
            }
        }
        snap.active_root = snap.tabs.first().cloned();
        snap
    }

    /// "3 tabs, 5 panes · ~/code/vanitty": the counts, and the first pane's
    /// folder with `home` shown as `~`.
    pub fn describe(&self, home: &str) -> String {
        let panes = self.tabs.iter().map(LayoutNode::pane_count).sum();
        let counts = count_text(self.tabs.len(), panes);
        let Some(folder) = self.tabs.iter().find_map(LayoutNode::first_folder) else {
            return counts;
        };
        let under_home = folder
            .strip_prefix(home)
            .filter(|rest| !home.is_empty() && (rest.is_empty() || rest.starts_with(['/', '\\'])));
        match under_home {
            Some(rest) => format!("{counts} · ~{rest}"),
            None => format!("{counts} · {folder}"),
        }
    }
}

/// "2 tabs, 4 panes", or just "2 tabs" with no splits.
pub fn count_text(tabs: usize, panes: usize) -> String {
    let noun = if tabs == 1 { "tab" } else { "tabs" };
    if panes == tabs {
        format!("{tabs} {noun}")
    } else {
        format!("{tabs} {noun}, {panes} panes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_support::Scratch;

    fn uids() -> impl FnMut(&str) -> String {
        let mut n = 0;
        move |prefix| {
            n += 1;
            format!("{prefix}{n}")
        }
    }

    fn sample() -> Layout {
        serde_json::from_str(
            r#"{"name": "work", "tabs": [
                {"cwd": "/home/me/code"},
                {"split": "right", "sizes": [2, 1], "panes": [
                    {"profile": "zsh"},
                    {"split": "down", "panes": [{}, {"cwd": "/tmp"}]}
                ]},
                {"split": "down", "panes": [{"cwd": "/x"}]}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn counts_and_describes() {
        let layout = sample();
        assert_eq!(layout.describe("/home/me"), "3 tabs, 5 panes · ~/code");
        assert_eq!(
            layout.describe("/home/m"),
            "3 tabs, 5 panes · /home/me/code"
        );
        assert_eq!(count_text(1, 1), "1 tab");
        assert_eq!(count_text(2, 4), "2 tabs, 4 panes");
    }

    #[test]
    fn opens_as_a_snapshot() {
        let snap = sample().to_snapshot("Default", uids());
        assert!(snap.is_valid());
        assert_eq!(snap.tabs.len(), 3);
        assert_eq!(snap.active_root.as_ref(), snap.tabs.first());
        let split = &snap.groups[&snap.tabs[1]];
        assert_eq!(split.direction, Some(Direction::Vertical));
        let sizes = split.sizes.as_ref().unwrap();
        assert!((sizes[0] - 2.0 / 3.0).abs() < 1e-9);
        let panes = snap.panes_in(&snap.tabs[1]);
        assert_eq!(panes.len(), 3);
        assert_eq!(snap.panes[panes[0]].profile, "zsh");
        assert_eq!(snap.panes[panes[1]].profile, "Default");
        assert_eq!(snap.active_sessions[&snap.tabs[1]], panes[0]);
        // A split of one is just its pane.
        let third = &snap.groups[&snap.tabs[2]];
        assert_eq!(
            snap.panes[third.session_uid.as_ref().unwrap()]
                .cwd
                .as_deref(),
            Some("/x")
        );
    }

    #[test]
    fn round_trips_through_a_snapshot() {
        let layout = Layout {
            name: "a".into(),
            tabs: vec![LayoutNode::Split(LayoutSplit {
                split: SplitDirection::Down,
                sizes: Some(vec![0.25, 0.75]),
                panes: vec![
                    LayoutNode::Pane(LayoutPane {
                        cwd: Some("/tmp".into()),
                        profile: None,
                    }),
                    LayoutNode::Pane(LayoutPane {
                        cwd: None,
                        profile: Some("fish".into()),
                    }),
                ],
            })],
        };
        let snap = layout.to_snapshot("Default", uids());
        assert_eq!(Layout::from_snapshot("a".into(), &snap, "Default"), layout);
    }

    #[test]
    fn loads_saves_and_updates() {
        let s = Scratch::new();
        assert_eq!(load(s.path()), []);
        let saved = update(s.path(), |mut l| {
            l.push(sample());
            l
        })
        .unwrap();
        assert_eq!(load(s.path()), saved);
        let text = std::fs::read_to_string(s.path().join(FILE)).unwrap();
        assert!(text.starts_with("{\n    \"layouts\": ["));
        assert!(text.ends_with("}\n"));
    }

    #[test]
    fn reads_hand_edited_files() {
        let text = r#"{
            // mine
            "layouts": [
                {"name": "ok", "tabs": [{"cwd": "/a"},]},
                {"name": "no tabs", "tabs": []},
                {"tabs": [{}]},
            ],
        }"#;
        let layouts = parse(text).unwrap();
        assert_eq!(layouts.len(), 1);
        assert_eq!(layouts[0].name, "ok");
    }

    #[test]
    fn broken_files_are_not_overwritten() {
        let s = Scratch::new();
        std::fs::write(s.path().join(FILE), "{ nope").unwrap();
        let err = update(s.path(), |l| l).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert_eq!(
            std::fs::read_to_string(s.path().join(FILE)).unwrap(),
            "{ nope"
        );
    }
}
