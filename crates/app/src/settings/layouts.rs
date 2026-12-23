//! The Saved layouts page.

use std::io;

use gpui::{
    Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _, px,
};
use vanitty_config::registry::matches_words;
use vanitty_host::layouts::{self, Layout};

use super::confirm::confirm;
use super::controls::{TextOptions, field_box, text_input};
use super::page::Page;
use super::row::error_line;
use super::theme::{BG2, MUTED};
use super::ui::{IconName, card, column, description, divide, empty, icon, row};
use crate::store::Store;

pub struct LayoutsPage {
    layouts: Vec<Layout>,
    error: Option<(usize, SharedString)>,
    _activation: Subscription,
}

/// Why the layout at `index` can't be called `name`.
fn name_error(layouts: &[Layout], index: usize, name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return Some("A layout needs a name.");
    }
    layouts
        .iter()
        .enumerate()
        .any(|(i, l)| i != index && l.name.eq_ignore_ascii_case(name))
        .then_some("Another layout has this name.")
}

impl LayoutsPage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Terminal windows save layouts, so look again on coming back.
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.reload(cx);
            }
        });
        Self {
            layouts: layouts::load(Store::global(cx).dir.path()),
            error: None,
            _activation: activation,
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let layouts = layouts::load(Store::global(cx).dir.path());
        if layouts != self.layouts {
            self.layouts = layouts;
            self.error = None;
        }
        cx.notify();
    }

    /// How many layouts match a search, or 1 when only the page does.
    pub fn count(&self, query: &str) -> usize {
        let info = Page::Layouts.info();
        let named = self
            .layouts
            .iter()
            .filter(|l| matches_words(query, &[&l.name]));
        named
            .count()
            .max(matches_words(query, &[info.title, info.subtitle]).into())
    }

    fn rename(&mut self, index: usize, name: &str, cx: &mut Context<Self>) -> bool {
        let name = name.trim().to_owned();
        if let Some(error) = name_error(&self.layouts, index, &name) {
            self.error = Some((index, error.into()));
            cx.notify();
            return false;
        }
        self.change(index, cx, |all, at| all[at].name = name)
    }

    fn delete(&mut self, index: usize, cx: &mut Context<Self>) {
        self.change(index, cx, |all, at| {
            all.remove(at);
        });
    }

    /// Changes the layout as it's on disk now, found by its old name.
    fn change(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Vec<Layout>, usize),
    ) -> bool {
        let Some(old) = self.layouts.get(index).map(|l| l.name.clone()) else {
            return false;
        };
        let result: io::Result<_> = layouts::update(Store::global(cx).dir.path(), |mut all| {
            if let Some(at) = all.iter().position(|l| l.name == old) {
                edit(&mut all, at);
            }
            all
        });
        cx.notify();
        match result {
            Ok(all) => {
                self.layouts = all;
                self.error = None;
                true
            }
            Err(error) => {
                self.error = Some((index, format!("Couldn't save layouts: {error}").into()));
                false
            }
        }
    }

    fn row(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let layout = &self.layouts[index];
        let home = std::env::home_dir().unwrap_or_default();
        let about = layout.describe(&home.to_string_lossy());
        let error = self.error.as_ref().filter(|(i, _)| *i == index);
        let name = layout.name.clone();
        let (read, write) = (cx.entity().downgrade(), cx.entity().downgrade());
        let options = TextOptions {
            label: "Layout name".into(),
            interface_font: true,
            ..TextOptions::default()
        };
        let shown = name.clone();
        let input = text_input(
            format!("layout-name:{name}").into(),
            options,
            move |cx| {
                read.upgrade()
                    .and_then(|page| page.read(cx).layouts.get(index).map(|l| l.name.clone()))
                    .unwrap_or_else(|| shown.clone())
                    .into()
            },
            move |text, cx| {
                write
                    .update(cx, |page, cx| page.rename(index, text, cx))
                    .unwrap_or(false)
            },
            window,
            cx,
        );
        let this = cx.entity();
        let delete = confirm(
            format!("layout-delete:{name}"),
            Some(IconName::Trash),
            "Delete layout",
            "Delete?",
            move |_, cx| this.update(cx, |page, cx| page.delete(index, cx)),
            window,
            cx,
        );
        row()
            .gap(px(12.))
            .min_h(px(60.))
            .py(px(10.))
            .pl(px(14.))
            .pr(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded(px(8.))
                    .bg(BG2)
                    .child(icon(IconName::PanelsTopLeft, 16.).text_color(MUTED)),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(row().child(
                        field_box(&input, error.is_some(), None, window, cx).max_w(px(300.)),
                    ))
                    .child(description(about).truncate())
                    .children(error.map(|(_, e)| error_line(e.clone()))),
            )
            .child(delete)
            .into_any_element()
    }
}

impl Render for LayoutsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = (0..self.layouts.len())
            .map(|i| self.row(i, window, cx))
            .collect();
        card()
            .mt(px(6.))
            .when(rows.is_empty(), |d| {
                d.child(empty(
                    "No saved layouts yet. In a terminal window, run Save Layout from the menu.",
                ))
            })
            .children(divide(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_not_empty() {
        let layout = |name: &str| Layout {
            name: name.into(),
            tabs: Vec::new(),
        };
        let all = [layout("Work"), layout("Home")];
        assert!(name_error(&all, 0, "").is_some());
        assert!(name_error(&all, 0, "home").is_some());
        assert!(name_error(&all, 0, "WORK").is_none());
        assert!(name_error(&all, 1, "Play").is_none());
    }
}
