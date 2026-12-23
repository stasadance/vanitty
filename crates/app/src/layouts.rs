//! The saved layouts, as every window that lists them shares them.
//!
//! Views read [`saved`] and observe [`Saved`]; every change goes to the file
//! first and then to all of them.

use gpui::{App, BorrowAppContext as _, Global};
use vanitty_host::layouts::{self, Layout};

use crate::store::Store;

#[derive(Default)]
pub struct Saved(Vec<Layout>);

impl Global for Saved {}

/// The layouts as last read. Views call [`refresh`] when they open.
pub fn saved(cx: &App) -> &[Layout] {
    cx.try_global::<Saved>().map_or(&[], |saved| &saved.0)
}

/// Reads the file again.
pub fn refresh(cx: &mut App) {
    show(layouts::load(Store::global(cx).dir.path()), cx);
}

fn show(layouts: Vec<Layout>, cx: &mut App) {
    if cx.default_global::<Saved>().0 != layouts {
        cx.update_global::<Saved, _>(|saved, _| saved.0 = layouts);
    }
}

/// Changes the layouts as they are on disk now. An error says why not.
fn change(cx: &mut App, change: impl FnOnce(&mut Vec<Layout>)) -> Result<(), String> {
    let changed = layouts::update(Store::global(cx).dir.path(), |mut all| {
        change(&mut all);
        all
    });
    let layouts = changed.map_err(|error| format!("Couldn't change your layouts: {error}"))?;
    show(layouts, cx);
    Ok(())
}

/// The layout that has `name`. Capitals don't make another name.
pub fn find(layouts: &[Layout], name: &str) -> Option<usize> {
    let lower = name.to_lowercase();
    layouts
        .iter()
        .position(|l| l.name == name)
        .or_else(|| layouts.iter().position(|l| l.name.to_lowercase() == lower))
}

/// Saves a layout in place of the one with its name, or at the end.
pub fn save(layout: Layout, cx: &mut App) -> Result<(), String> {
    change(cx, |all| put(all, layout))
}

fn put(layouts: &mut Vec<Layout>, layout: Layout) {
    match find(layouts, &layout.name) {
        Some(index) => layouts[index] = layout,
        None => layouts.push(layout),
    }
}

/// Puts a deleted layout back where it was, unless its name is taken again.
pub fn restore(layout: Layout, index: usize, cx: &mut App) -> Result<(), String> {
    change(cx, |all| put_back(all, layout, index))
}

fn put_back(layouts: &mut Vec<Layout>, layout: Layout, index: usize) {
    if find(layouts, &layout.name).is_none() {
        layouts.insert(index.min(layouts.len()), layout);
    }
}

pub fn rename(from: &str, to: &str, cx: &mut App) -> Result<(), String> {
    let to = to.trim();
    if to == from {
        return Ok(());
    }
    check_name(saved(cx), from, to)?;
    change(cx, |all| {
        if let Some(index) = find(all, from) {
            to.clone_into(&mut all[index].name);
        }
    })
}

/// Whether the layout `from` can be called `to`.
fn check_name(layouts: &[Layout], from: &str, to: &str) -> Result<(), String> {
    if to.is_empty() {
        return Err("A layout needs a name.".into());
    }
    match find(layouts, to) {
        Some(index) if layouts[index].name != from => Err(format!(
            "There's already a layout named “{}”.",
            layouts[index].name
        )),
        _ => Ok(()),
    }
}

/// Deletes a layout. Returns where it was.
pub fn delete(name: &str, cx: &mut App) -> Result<usize, String> {
    let index = find(saved(cx), name).unwrap_or_default();
    change(cx, |all| all.retain(|l| l.name != name))?;
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(name: &str, tabs: usize) -> Layout {
        let pane = layouts::LayoutNode::Pane(layouts::LayoutPane::default());
        Layout {
            name: name.into(),
            tabs: vec![pane; tabs],
        }
    }

    fn names(layouts: &[Layout]) -> Vec<&str> {
        layouts.iter().map(|l| l.name.as_str()).collect()
    }

    #[test]
    fn saving_replaces_by_name() {
        let mut all = vec![layout("a", 1), layout("b", 1)];
        put(&mut all, layout("A", 3));
        assert_eq!(names(&all), ["A", "b"]);
        assert_eq!(all[0].tabs.len(), 3);
        put(&mut all, layout("c", 1));
        assert_eq!(names(&all), ["A", "b", "c"]);
    }

    #[test]
    fn undo_puts_a_layout_back() {
        let mut all = vec![layout("a", 1), layout("c", 1)];
        put_back(&mut all, layout("b", 2), 1);
        assert_eq!(names(&all), ["a", "b", "c"]);
        put_back(&mut all, layout("B", 9), 0);
        assert_eq!(all[1].tabs.len(), 2);
        let mut all = Vec::new();
        put_back(&mut all, layout("z", 1), 5);
        assert_eq!(names(&all), ["z"]);
    }

    #[test]
    fn names_are_unique_and_not_empty() {
        let all = [layout("Work", 1), layout("Home", 1)];
        assert!(check_name(&all, "Work", "").is_err());
        assert!(check_name(&all, "Work", "home").is_err());
        assert!(check_name(&all, "Work", "WORK").is_ok());
        assert!(check_name(&all, "Home", "Play").is_ok());
    }
}
