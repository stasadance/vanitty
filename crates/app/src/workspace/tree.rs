//! The panes of one tab: a tree of splits, kept free of any UI.

use std::fmt;
use std::sync::Arc;

pub use vanitty_host::session::Direction;

/// The smallest share of a split a pane can be dragged down to.
pub const MIN_SHARE: f64 = 0.05;

/// Edges closer than this are the same edge, as summed shares are inexact.
const EDGE: f64 = 1e-9;

/// Which way to look from a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

/// Where a pane lies in its tab, each axis running from 0 to 1.
#[derive(Debug, Clone, Copy)]
struct Area {
    x: (f64, f64),
    y: (f64, f64),
}

impl Area {
    /// How much of an edge `other` shares with this on `side`.
    fn shared_edge(self, other: Self, side: Side) -> f64 {
        let (gap, a, b) = match side {
            Side::Left => (self.x.0 - other.x.1, self.y, other.y),
            Side::Right => (self.x.1 - other.x.0, self.y, other.y),
            Side::Up => (self.y.0 - other.y.1, self.x, other.x),
            Side::Down => (self.y.1 - other.y.0, self.x, other.x),
        };
        if gap.abs() < EDGE {
            a.1.min(b.1) - a.0.max(b.0)
        } else {
            0.0
        }
    }
}

/// Names a pane. It also names the pane's shell history, so it is kept
/// across restarts.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(Arc<str>);

impl PaneId {
    pub fn new(id: &str) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PaneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Panes side by side (`Vertical` dividers) or stacked (`Horizontal`).
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    pub direction: Direction,
    /// At least two.
    pub children: Vec<Node>,
    /// Each child's share of the space, summing to 1.
    pub sizes: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Pane(PaneId),
    Split(Split),
}

/// The split to follow at each level to reach a node.
pub type Path = Vec<usize>;

fn even(count: usize) -> Vec<f64> {
    #[allow(clippy::cast_precision_loss)]
    let share = 1.0 / count as f64;
    vec![share; count]
}

impl Split {
    /// Even shares when `sizes` doesn't fit `children`.
    pub fn new(direction: Direction, children: Vec<Node>, sizes: Option<Vec<f64>>) -> Self {
        let total: f64 = sizes.iter().flatten().sum();
        let sizes = sizes
            .filter(|s| s.len() == children.len() && total > 0.0 && s.iter().all(|x| *x > 0.0))
            .map_or_else(
                || even(children.len()),
                |s| s.into_iter().map(|x| x / total).collect(),
            );
        Self {
            direction,
            children,
            sizes,
        }
    }

    /// Adds a child after `index`, taking an even share from the others.
    fn insert_after(&mut self, index: usize, node: Node) {
        #[allow(clippy::cast_precision_loss)]
        let share = 1.0 / (self.sizes.len() + 1) as f64;
        for size in &mut self.sizes {
            *size *= 1.0 - share;
        }
        self.children.insert(index + 1, node);
        self.sizes.insert(index + 1, share);
    }

    /// Shares out the space of a child that was taken out.
    fn free_space(&mut self, index: usize) {
        let freed = self.sizes.remove(index);
        #[allow(clippy::cast_precision_loss)]
        let extra = freed / self.sizes.len().max(1) as f64;
        for size in &mut self.sizes {
            *size += extra;
        }
    }

    /// Moves the divider after child `index` so that child ends `position`
    /// (0 to 1) of the way along the split. Neither neighbor gets smaller
    /// than [`MIN_SHARE`].
    pub fn drag_divider(&mut self, index: usize, position: f64) {
        let Some(pair) = self.pair(index) else {
            return;
        };
        let before: f64 = self.sizes[..index].iter().sum();
        let min = MIN_SHARE.min(pair / 2.0);
        let first = (position - before).clamp(min, pair - min);
        self.sizes[index] = first;
        self.sizes[index + 1] = pair - first;
    }

    /// Splits the space of the two children around divider `index` evenly.
    pub fn even_divider(&mut self, index: usize) {
        if let Some(pair) = self.pair(index) {
            self.sizes[index] = pair / 2.0;
            self.sizes[index + 1] = pair / 2.0;
        }
    }

    fn pair(&self, index: usize) -> Option<f64> {
        Some(self.sizes.get(index)? + self.sizes.get(index + 1)?)
    }
}

impl Node {
    /// The panes under this node, in visual order.
    pub fn panes(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.visit(&mut |pane| out.push(pane.clone()));
        out
    }

    fn visit(&self, f: &mut impl FnMut(&PaneId)) {
        match self {
            Self::Pane(pane) => f(pane),
            Self::Split(split) => split.children.iter().for_each(|c| c.visit(f)),
        }
    }

    /// The pane next to `pane` on `side`: the one sharing the most of its
    /// edge, or the first of equals.
    pub fn beside(&self, pane: &PaneId, side: Side) -> Option<PaneId> {
        let mut areas = Vec::new();
        let whole = Area {
            x: (0.0, 1.0),
            y: (0.0, 1.0),
        };
        self.lay_out(whole, &mut areas);
        let (_, from) = *areas.iter().find(|(id, _)| *id == pane)?;
        let mut best = None;
        let mut most = 0.0;
        for (id, area) in areas {
            let shared = from.shared_edge(area, side);
            if shared > most + EDGE {
                most = shared;
                best = Some(id);
            }
        }
        best.cloned()
    }

    fn lay_out<'a>(&'a self, area: Area, out: &mut Vec<(&'a PaneId, Area)>) {
        match self {
            Self::Pane(pane) => out.push((pane, area)),
            Self::Split(split) => {
                let (mut start, end) = match split.direction {
                    Direction::Vertical => area.x,
                    Direction::Horizontal => area.y,
                };
                let length = end - start;
                for (child, size) in split.children.iter().zip(&split.sizes) {
                    let along = (start, start + size * length);
                    start = along.1;
                    let area = match split.direction {
                        Direction::Vertical => Area { x: along, ..area },
                        Direction::Horizontal => Area { y: along, ..area },
                    };
                    child.lay_out(area, out);
                }
            }
        }
    }

    pub fn contains(&self, pane: &PaneId) -> bool {
        match self {
            Self::Pane(p) => p == pane,
            Self::Split(split) => split.children.iter().any(|c| c.contains(pane)),
        }
    }

    /// Opens `new` after `target`. In a split that already runs in
    /// `direction` it becomes a sibling; otherwise `target`'s place turns
    /// into a new split. False when `target` isn't here.
    pub fn split(&mut self, target: &PaneId, new: PaneId, direction: Direction) -> bool {
        match self {
            Self::Pane(pane) if pane == target => {
                let children = vec![Self::Pane(pane.clone()), Self::Pane(new)];
                *self = Self::Split(Split::new(direction, children, None));
                true
            }
            Self::Pane(_) => false,
            Self::Split(split) => {
                let Some(index) = split.children.iter().position(|c| c.contains(target)) else {
                    return false;
                };
                if split.direction == direction && matches!(split.children[index], Self::Pane(_)) {
                    split.insert_after(index, Self::Pane(new));
                    return true;
                }
                split.children[index].split(target, new, direction)
            }
        }
    }

    /// Takes `pane` out. A split left with one child becomes that child.
    /// None when `pane` was all this node held.
    pub fn without(self, pane: &PaneId) -> Option<Self> {
        match self {
            Self::Pane(p) => (p != *pane).then_some(Self::Pane(p)),
            Self::Split(mut split) => {
                let Some(index) = split.children.iter().position(|c| c.contains(pane)) else {
                    return Some(Self::Split(split));
                };
                match split.children.remove(index).without(pane) {
                    Some(child) => split.children.insert(index, child),
                    None => split.free_space(index),
                }
                if split.children.len() == 1 {
                    return split.children.pop();
                }
                Some(Self::Split(split))
            }
        }
    }

    /// The split at `path`, followed from this node.
    pub fn split_at(&mut self, path: &[usize]) -> Option<&mut Split> {
        let Self::Split(split) = self else {
            return None;
        };
        match path.split_first() {
            None => Some(split),
            Some((first, rest)) => split.children.get_mut(*first)?.split_at(rest),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Direction = Direction::Vertical;
    const DOWN: Direction = Direction::Horizontal;

    fn id(name: &str) -> PaneId {
        PaneId::new(name)
    }

    fn pane(name: &str) -> Node {
        Node::Pane(id(name))
    }

    fn names(node: &Node) -> Vec<String> {
        node.panes().iter().map(|p| p.as_str().to_owned()).collect()
    }

    fn as_split(node: &Node) -> &Split {
        match node {
            Node::Split(split) => split,
            Node::Pane(p) => panic!("{p:?} isn't a split"),
        }
    }

    fn assert_sizes(split: &Split, expected: &[f64]) {
        assert_eq!(split.sizes.len(), expected.len());
        for (a, b) in split.sizes.iter().zip(expected) {
            assert!((a - b).abs() < 1e-9, "{:?} != {expected:?}", split.sizes);
        }
    }

    #[test]
    fn same_direction_adds_a_sibling() {
        let mut root = pane("a");
        assert!(root.split(&id("a"), id("b"), RIGHT));
        assert!(root.split(&id("a"), id("c"), RIGHT));
        assert_eq!(names(&root), ["a", "c", "b"]);
        let split = as_split(&root);
        assert_eq!(split.children.len(), 3);
        assert_sizes(split, &even(3));
    }

    #[test]
    fn other_direction_nests() {
        let mut root = pane("a");
        root.split(&id("a"), id("b"), RIGHT);
        root.split(&id("b"), id("c"), DOWN);
        assert_eq!(names(&root), ["a", "b", "c"]);
        let split = as_split(&root);
        assert_eq!(split.children.len(), 2);
        assert_eq!(as_split(&split.children[1]).direction, DOWN);
        assert!(!root.split(&id("missing"), id("d"), DOWN));
        assert_eq!(names(&root), ["a", "b", "c"]);
    }

    #[test]
    fn a_sibling_keeps_the_others_proportions() {
        let mut root = Node::Split(Split::new(
            RIGHT,
            vec![pane("a"), pane("b")],
            Some(vec![3.0, 1.0]),
        ));
        root.split(&id("b"), id("c"), RIGHT);
        assert_sizes(as_split(&root), &[0.5, 1.0 / 6.0, 1.0 / 3.0]);
    }

    #[test]
    fn closing_collapses_and_shares_space() {
        let mut root = pane("a");
        root.split(&id("a"), id("b"), RIGHT);
        root.split(&id("b"), id("c"), DOWN);
        let root = root.without(&id("b")).unwrap();
        assert_eq!(as_split(&root).children, [pane("a"), pane("c")]);
        let root = root.without(&id("a")).unwrap();
        assert_eq!(root, pane("c"));
        assert_eq!(root.without(&id("c")), None);

        let three = Node::Split(Split::new(
            RIGHT,
            vec![pane("a"), pane("b"), pane("c")],
            Some(vec![0.5, 0.3, 0.2]),
        ));
        let two = three.without(&id("a")).unwrap();
        assert_sizes(as_split(&two), &[0.55, 0.45]);
        assert_eq!(two.clone().without(&id("missing")), Some(two));
    }

    #[test]
    fn dividers_stop_at_the_minimum() {
        let mut split = Split::new(RIGHT, vec![pane("a"), pane("b"), pane("c")], None);
        split.drag_divider(0, 0.5);
        assert_sizes(&split, &[0.5, 1.0 / 6.0, 1.0 / 3.0]);
        split.drag_divider(0, 0.9);
        assert_sizes(&split, &[2.0 / 3.0 - 0.05, 0.05, 1.0 / 3.0]);
        split.drag_divider(0, -1.0);
        assert_sizes(&split, &[0.05, 2.0 / 3.0 - 0.05, 1.0 / 3.0]);
        split.even_divider(1);
        let half = (1.0 - 0.05) / 2.0;
        assert_sizes(&split, &[0.05, half, half]);
        split.drag_divider(2, 0.5);
        split.even_divider(9);
        assert_sizes(&split, &[0.05, half, half]);
    }

    #[test]
    fn finds_splits_by_path() {
        let mut root = pane("a");
        root.split(&id("a"), id("b"), RIGHT);
        root.split(&id("b"), id("c"), DOWN);
        assert_eq!(root.split_at(&[]).unwrap().direction, RIGHT);
        assert_eq!(root.split_at(&[1]).unwrap().direction, DOWN);
        assert!(root.split_at(&[0]).is_none());
        assert!(root.split_at(&[4]).is_none());
    }

    #[test]
    fn finds_the_pane_on_each_side() {
        // a | b
        //   | c | d
        let mut root = pane("a");
        root.split(&id("a"), id("b"), RIGHT);
        root.split(&id("b"), id("c"), DOWN);
        root.split(&id("c"), id("d"), RIGHT);
        let beside = |root: &Node, from: &str, side| {
            root.beside(&id(from), side)
                .map_or_default(|p| p.as_str().to_owned())
        };
        for (from, side, to) in [
            ("a", Side::Right, "b"),
            ("a", Side::Left, ""),
            ("a", Side::Up, ""),
            ("a", Side::Down, ""),
            ("b", Side::Left, "a"),
            ("b", Side::Down, "c"),
            ("b", Side::Right, ""),
            ("c", Side::Left, "a"),
            ("c", Side::Right, "d"),
            ("c", Side::Up, "b"),
            ("d", Side::Left, "c"),
            ("d", Side::Up, "b"),
            ("missing", Side::Up, ""),
        ] {
            assert_eq!(beside(&root, from, side), to, "{from} {side:?}");
        }
        // Now c and d take up more of a's edge than b.
        root.split_at(&[1]).unwrap().drag_divider(0, 0.2);
        assert_eq!(beside(&root, "a", Side::Right), "c");
    }

    #[test]
    fn bad_saved_sizes_become_even() {
        for sizes in [vec![1.0], vec![0.0, 0.0], vec![1.0, -0.5]] {
            let split = Split::new(DOWN, vec![pane("a"), pane("b")], Some(sizes));
            assert_sizes(&split, &[0.5, 0.5]);
        }
    }
}
