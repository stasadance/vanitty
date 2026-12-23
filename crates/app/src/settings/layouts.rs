//! The Saved layouts page.

use gpui::{
    App, Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _, px,
};
use vanitty_config::registry::matches_words;
use vanitty_host::layouts::Layout;

use super::confirm::confirm;
use super::controls::{TextOptions, field_box, text_input};
use super::page::Page;
use super::row::error_line;
use super::theme::{BG2, MUTED};
use super::ui::{IconName, card, column, description, divide, empty, icon, row};
use crate::layouts::{self, Saved, saved};

pub struct LayoutsPage {
    /// What went wrong with the layout of this name.
    error: Option<(String, SharedString)>,
    _changes: Subscription,
}

impl LayoutsPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        layouts::refresh(cx);
        Self {
            error: None,
            _changes: cx.observe_global::<Saved>(|_, cx| cx.notify()),
        }
    }

    /// How many layouts match a search, or 1 when only the page does.
    pub fn count(query: &str, cx: &App) -> usize {
        let info = Page::Layouts.info();
        let named = saved(cx)
            .iter()
            .filter(|l| matches_words(query, &[&l.name]));
        named
            .count()
            .max(matches_words(query, &[info.title, info.subtitle]).into())
    }

    fn rename(&mut self, from: &str, to: &str, cx: &mut Context<Self>) -> bool {
        let result = layouts::rename(from, to, cx);
        self.settle(from, result, cx)
    }

    fn delete(&mut self, name: &str, cx: &mut Context<Self>) {
        let result = layouts::delete(name, cx).map(drop);
        self.settle(name, result, cx);
    }

    /// Shows or clears the error of a change to `name`. Returns whether it
    /// worked.
    fn settle(&mut self, name: &str, result: Result<(), String>, cx: &mut Context<Self>) -> bool {
        self.error = result.err().map(|error| (name.to_owned(), error.into()));
        cx.notify();
        self.error.is_none()
    }

    fn row(
        &self,
        layout: &Layout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let home = std::env::home_dir().unwrap_or_default();
        let about = layout.describe(&home.to_string_lossy());
        let error = self.error.as_ref().filter(|(name, _)| *name == layout.name);
        let name = layout.name.clone();
        let write = cx.entity().downgrade();
        let options = TextOptions {
            label: "Layout name".into(),
            interface_font: true,
            ..TextOptions::default()
        };
        let shown: SharedString = name.clone().into();
        let old = name.clone();
        let input = text_input(
            format!("layout-name:{name}").into(),
            options,
            // The id has the name, so a new name makes a new input.
            move |_| shown.clone(),
            move |text, cx| {
                write
                    .update(cx, |page, cx| page.rename(&old, text, cx))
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
            move |_, cx| this.update(cx, |page, cx| page.delete(&name, cx)),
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
        let layouts = saved(cx).to_vec();
        let rows: Vec<_> = layouts
            .iter()
            .map(|layout| self.row(layout, window, cx))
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
